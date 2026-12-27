// SPDX-License-Identifier: LicenseRef-Proprietary

//! The UDS listener and the per-connection loop.
//!
//! The server binds `runtime.sock`, sets its mode to 0600, writes the start
//! line to the caller's stderr value and gives each accepted connection its
//! own thread, so an idle client cannot block another. Each connection reads
//! one 64 KiB chunk per event through [`cu_core::uds::conn::Connection`]
//! (`DESIGN.md` §6.1).

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use cu_core::paths::{InstallPaths, PathsError};
use cu_core::uds::approval::ApprovalSecret;
use cu_core::uds::conn::{
    Connection, ReadEvent, SEND_RETRY_DELAY, STALL_LINE, SendError, write_frame_with,
};
use cu_core::uds::menu::SharedMenuOwners;
use cu_core::uds::token::{Token, TokenError};
use cu_macos::codesign::{self, PeerTier, PeerVerdict};
use cu_macos::lock::{LockError, SingleInstanceLock};

use cu_service::admin::PreviewStore;
use cu_service::lifecycle::{LifecycleHook, NoRecordingHook};
use cu_service::recording::RecordingCoordinator;
use cu_service::watchdog::{
    ListenerHealth, SharedWatchdogStatus, SocketIdentity, TickOutcome, Watchdog, WatchdogStatus,
    probe_listener, socket_identity,
};

use crate::dispatch;
use crate::handlers::{EngineState, HandlerPlatform, SharedInputState, SharedSystemStateRegistry};

/// The start line that the server writes to stderr before it accepts.
pub const START_LINE: &str = "anton-cu runtime: listening on UDS\n";

/// The mode of the runtime socket: only the user may read or write it.
pub const SOCKET_MODE: u32 = 0o600;

/// The accept poll interval while the listener waits for a connection.
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(10);

/// The connection read timeout so an idle thread observes the stop flag.
const CONNECTION_READ_TIMEOUT: Duration = Duration::from_millis(50);

/// The test approval secret that the test-only serve helpers attach.
#[cfg(test)]
const TEST_APPROVAL_TEXT: &str = "fedcba98-7654-3210-fedc-ba9876543210";

/// The test stop flag that never requests shutdown.
#[cfg(test)]
static TEST_STOP: AtomicBool = AtomicBool::new(false);

/// Build the test-only approval secret for the test serve helpers.
#[cfg(test)]
fn test_approval_secret() -> ApprovalSecret {
    ApprovalSecret::from_bytes(*b"fedcba98-7654-3210-fedc-ba9876543210")
}

/// The version and identity that the runtime reports in the handshake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInfo {
    /// The runtime crate version.
    pub runtime_version: &'static str,
    /// The lowercase hex SHA-256 of the running executable, when readable.
    pub service_identity: Option<String>,
}

impl Default for ServerInfo {
    fn default() -> Self {
        Self {
            runtime_version: env!("CARGO_PKG_VERSION"),
            service_identity: cu_core::uds::handshake::executable_sha256(),
        }
    }
}

/// The stop flag and lifecycle hook for one server run.
struct Lifecycle<'a> {
    stop: &'a AtomicBool,
    hook: &'a mut dyn LifecycleHook,
}

/// Return the preview store shared by every connection.
///
/// Use the recording coordinator's store when a coordinator exists, so the
/// preview producer and `preview.get` share one instance; otherwise return an
/// empty shared store.
fn connection_preview_store(recording: Option<&RecordingCoordinator>) -> PreviewStore {
    recording.map_or_else(PreviewStore::shared, RecordingCoordinator::preview_store)
}

/// Bind the runtime socket, write the start line and serve connections.
///
/// Each accepted connection runs on its own thread. SIGTERM and SIGINT request
/// a clean shutdown through the installed shutdown flag.
///
/// # Errors
///
/// Return [`ServerError`] when another instance holds the lock or when the
/// state root, the token or the socket fails.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the binary calls run_with_hook; run keeps the no-hook default for tests"
    )
)]
pub fn run(
    paths: &InstallPaths,
    apps: &(impl HandlerPlatform + Sync),
    info: &ServerInfo,
    out: &mut (impl Write + Send),
) -> Result<(), ServerError> {
    let mut hook = NoRecordingHook;
    run_with_hook(paths, apps, info, out, &mut hook)
}

/// Bind the runtime socket, write the start line and serve connections with an injected hook.
///
/// Each accepted connection runs on its own thread. SIGTERM and SIGINT request
/// a clean shutdown through the installed shutdown flag. The hook receives the
/// startup event after the start line and the shutdown event before the socket
/// is removed.
///
/// # Errors
///
/// Return [`ServerError`] when another instance holds the lock or when the
/// state root, the token or the socket fails.
pub fn run_with_hook(
    paths: &InstallPaths,
    apps: &(impl HandlerPlatform + Sync),
    info: &ServerInfo,
    out: &mut (impl Write + Send),
    hook: &mut dyn LifecycleHook,
) -> Result<(), ServerError> {
    let signal = cu_macos::signals::install_shutdown_handlers()
        .map_err(|error| ServerError::Signals(error.code()))?;
    let stop = signal.flag();
    run_connections(paths, apps, info, out, usize::MAX, Lifecycle { stop, hook })
}

/// Bind, announce and serve at most `limit` connections on separate threads.
///
/// A `usize::MAX` limit serves until the stop flag is set or an accept fails.
/// Finished handles leave the list each pass, so an unbounded server keeps no
/// per-connection state.
///
/// # Errors
///
/// Return [`ServerError`] when another instance holds the lock or when the
/// state root, the token or the socket fails.
fn run_connections(
    paths: &InstallPaths,
    apps: &(impl HandlerPlatform + Sync),
    info: &ServerInfo,
    out: &mut (impl Write + Send),
    limit: usize,
    lifecycle: Lifecycle<'_>,
) -> Result<(), ServerError> {
    let policy = codesign::from_env();
    let gate = |stream: &UnixStream| codesign::accepts(stream.as_raw_fd(), &policy);
    run_connections_with_gate(paths, apps, info, out, limit, &gate, lifecycle)
}

/// Bind, announce and serve at most `limit` connections behind an injected gate.
///
/// # Errors
///
/// Return [`ServerError`] when another instance holds the lock or when the
/// state root, the token or the socket fails.
fn run_connections_with_gate(
    paths: &InstallPaths,
    apps: &(impl HandlerPlatform + Sync),
    info: &ServerInfo,
    out: &mut (impl Write + Send),
    limit: usize,
    gate: &impl Fn(&UnixStream) -> PeerVerdict,
    lifecycle: Lifecycle<'_>,
) -> Result<(), ServerError> {
    let Lifecycle { stop, hook } = lifecycle;
    paths.ensure_root()?;
    let lock = acquire_instance_lock(paths)?;
    let token = ensure_token(paths)?;
    let approval = ensure_approval(paths)?;
    let (listener, mut identity) = bind_with_identity(paths)?;
    let clock = dispatch::platform_clock(apps);
    let mut watchdog = Watchdog::new(clock);
    let watchdog_status = SharedWatchdogStatus::new(watchdog.arm());
    out.write_all(START_LINE.as_bytes())
        .map_err(ServerError::from_io)?;
    out.flush().map_err(ServerError::from_io)?;
    hook.on_startup();
    let out = Mutex::new(out);
    let out_ref = &out;
    let token_ref = &token;
    let approval_ref = &approval;
    let info_ref = info;
    let system_state = SharedSystemStateRegistry::new();
    let recording = hook.recording_coordinator().or_else(|| {
        apps.recording_coordinator(paths.state_root().join(cu_core::record::RECORDINGS_DIR))
    });
    let preview = connection_preview_store(recording.as_ref());
    let input = SharedInputState::from_platform(apps);
    let menu_owners = SharedMenuOwners::new();
    let state_root = paths.state_root().to_path_buf();
    let outcome = thread::scope(|scope| -> Result<(), ServerError> {
        let mut listener = listener;
        let mut handles = Vec::new();
        let mut seen = 0_usize;
        while seen < limit && !stop.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _address)) => {
                    seen = seen.saturating_add(1);
                    stream
                        .set_nonblocking(false)
                        .map_err(ServerError::from_io)?;
                    let peer_tier = match gate(&stream) {
                        PeerVerdict::Accepted(tier) => tier,
                        PeerVerdict::Rejected(rejection) => {
                            let line = rejection.log_line();
                            let mut writer = lock_recovering(out_ref);
                            writer
                                .write_all(line.as_bytes())
                                .map_err(ServerError::from_io)?;
                            writer.flush().map_err(ServerError::from_io)?;
                            drop(stream);
                            continue;
                        }
                    };
                    let system_state = system_state.clone();
                    let preview = preview.clone();
                    let recording = recording.clone();
                    let input = input.clone();
                    let menu_owners = menu_owners.clone();
                    let watchdog_status = watchdog_status.clone();
                    let state_root = state_root.clone();
                    handles.push(scope.spawn(move || {
                        let mut writer = LockedWriter { out: out_ref };
                        serve_with_registry_input(
                            stream,
                            token_ref,
                            approval_ref,
                            apps,
                            info_ref,
                            &mut writer,
                            ConnectionShared {
                                system_state,
                                preview,
                                recording,
                                input,
                                menu_owners,
                                peer_tier,
                                watchdog: Some(watchdog_status),
                                state_root: Some(state_root),
                                stop,
                            },
                        )
                    }));
                    handles.retain(|handle| !handle.is_finished());
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let _ = sync_watchdog(
                        &mut watchdog,
                        &mut listener,
                        paths,
                        &mut identity,
                        &watchdog_status,
                    );
                    thread::sleep(ACCEPT_POLL_INTERVAL);
                }
                Err(error) => return Err(ServerError::from_io(error)),
            }
        }
        drop(listener);
        for handle in handles {
            handle
                .join()
                .map_err(|_| ServerError::Io(io::ErrorKind::Other))??;
        }
        Ok(())
    });
    hook.on_shutdown();
    let removal = remove_runtime_socket(paths);
    drop(lock);
    outcome?;
    removal?;
    Ok(())
}

/// Serialise writes from the connection threads onto one output.
struct LockedWriter<'a, W> {
    out: &'a Mutex<W>,
}

impl<W: Write> Write for LockedWriter<'_, W> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        lock_recovering(self.out).write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        lock_recovering(self.out).flush()
    }
}

/// Lock `mutex`, recovering from a poisoned lock.
fn lock_recovering<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Acquire the single-instance lock or map its failure to [`ServerError`].
fn acquire_instance_lock(paths: &InstallPaths) -> Result<SingleInstanceLock, ServerError> {
    SingleInstanceLock::acquire(&paths.runtime_lock()).map_err(|error| match error {
        LockError::Held => ServerError::AlreadyRunning,
        LockError::Io(kind) => ServerError::Io(kind),
    })
}

/// Remove the runtime socket path, ignoring an absent path.
fn remove_runtime_socket(paths: &InstallPaths) -> Result<(), ServerError> {
    match fs::remove_file(paths.runtime_socket()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(ServerError::from_io(error)),
    }
}

/// Bind and chmod the runtime socket and create the lock file.
///
/// # Errors
///
/// Return [`ServerError`] when the root, the lock or the socket cannot be
/// prepared.
fn bind(paths: &InstallPaths) -> Result<UnixListener, ServerError> {
    paths.ensure_root()?;
    // RT12/D-06: `runtime.sock.lock` exists from the first run. The advisory
    // lock itself is held by `acquire_instance_lock` on this same path.
    paths.ensure_lock()?;
    remove_runtime_socket(paths)?;
    let path = paths.runtime_socket();
    let listener = UnixListener::bind(&path).map_err(ServerError::from_io)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(SOCKET_MODE))
        .map_err(ServerError::from_io)?;
    listener
        .set_nonblocking(true)
        .map_err(ServerError::from_io)?;
    Ok(listener)
}

/// Bind the socket and return the listener with its path device/inode identity.
///
/// # Errors
///
/// Return [`ServerError`] when binding or the path metadata fails.
fn bind_with_identity(paths: &InstallPaths) -> Result<(UnixListener, SocketIdentity), ServerError> {
    let listener = bind(paths)?;
    let identity = socket_identity(&paths.runtime_socket()).map_err(ServerError::from_io)?;
    Ok((listener, identity))
}

/// Run one watchdog step for the accept loop and publish the live status.
///
/// A healthy listener is probed for descriptor validity and path identity. A
/// `rebinding` watchdog attempts a fresh bind. The shared status is updated
/// after every tick.
fn sync_watchdog(
    watchdog: &mut Watchdog<'_>,
    listener: &mut UnixListener,
    paths: &InstallPaths,
    identity: &mut SocketIdentity,
    shared: &SharedWatchdogStatus,
) -> TickOutcome {
    let rebinding = watchdog.status() == WatchdogStatus::Rebinding;
    let socket_path = paths.runtime_socket();
    let outcome = watchdog.tick(|| {
        if rebinding {
            rebind_listener(listener, paths, identity)
        } else {
            probe_listener(listener, &socket_path, *identity)
        }
    });
    shared.set(watchdog.status());
    outcome
}

/// Attempt a rebind and return the resulting listener health.
fn rebind_listener(
    listener: &mut UnixListener,
    paths: &InstallPaths,
    identity: &mut SocketIdentity,
) -> ListenerHealth {
    match bind_with_identity(paths) {
        Ok((replacement, new_identity)) => {
            *identity = new_identity;
            *listener = replacement;
            ListenerHealth::Healthy
        }
        Err(_) => ListenerHealth::PathMissingOrReplaced,
    }
}

/// Read the runtime token or create the root and token on a first run.
///
/// A first run has no state root, so `read_token` returns `MissingRoot`; a
/// later run whose token file was removed returns `Io(NotFound)`. Both create
/// the 0700 root and the 0600 token.
///
/// # Errors
///
/// Return [`ServerError`] when the token cannot be read, created or written.
pub(crate) fn ensure_token(paths: &InstallPaths) -> Result<Token, ServerError> {
    match paths.read_token() {
        Ok(token) => Ok(token),
        Err(PathsError::Io(io::ErrorKind::NotFound) | PathsError::MissingRoot) => {
            let token = Token::new();
            paths.write_token(&token)?;
            Ok(token)
        }
        Err(error) => Err(ServerError::Paths(error)),
    }
}

/// Read the approval secret or create a distinct one on a first run.
///
/// A first run has no state root, so `read_approval` returns `MissingRoot`;
/// a later run whose approval file was removed returns `Io(NotFound)`. Both
/// create the 0700 root and the 0600 approval secret.
///
/// # Errors
///
/// Return [`ServerError`] when the approval secret cannot be read, created or
/// written.
pub(crate) fn ensure_approval(paths: &InstallPaths) -> Result<ApprovalSecret, ServerError> {
    match paths.read_approval() {
        Ok(secret) => Ok(secret),
        Err(PathsError::Io(io::ErrorKind::NotFound) | PathsError::MissingRoot) => {
            let secret = ApprovalSecret::new();
            paths.write_approval(&secret)?;
            Ok(secret)
        }
        Err(error) => Err(ServerError::Paths(error)),
    }
}

/// Serve one accepted connection until it closes or a send stalls.
///
/// # Errors
///
/// Return [`ServerError::Io`] when a socket mode cannot be changed.
#[cfg(test)]
fn serve(
    stream: UnixStream,
    token: &Token,
    apps: &impl HandlerPlatform,
    info: &ServerInfo,
    out: &mut impl Write,
) -> Result<(), ServerError> {
    serve_with_registry(
        stream,
        token,
        apps,
        info,
        out,
        SharedSystemStateRegistry::new(),
        PreviewStore::new(),
    )
}

/// Serve one connection with a shared system-state registry and preview store.
///
/// # Errors
///
/// Return [`ServerError::Io`] when a socket mode cannot be changed.
#[cfg(test)]
fn serve_with_registry(
    stream: UnixStream,
    token: &Token,
    apps: &impl HandlerPlatform,
    info: &ServerInfo,
    out: &mut impl Write,
    system_state: SharedSystemStateRegistry,
    preview: PreviewStore,
) -> Result<(), ServerError> {
    let approval = test_approval_secret();
    serve_with_registry_input(
        stream,
        token,
        &approval,
        apps,
        info,
        out,
        ConnectionShared {
            system_state,
            preview,
            recording: None,
            input: SharedInputState::new(),
            menu_owners: SharedMenuOwners::new(),
            peer_tier: PeerTier::Tool,
            watchdog: None,
            state_root: None,
            stop: &TEST_STOP,
        },
    )
}

struct ConnectionShared<'a> {
    system_state: SharedSystemStateRegistry,
    preview: PreviewStore,
    recording: Option<RecordingCoordinator>,
    input: SharedInputState,
    menu_owners: SharedMenuOwners,
    peer_tier: PeerTier,
    watchdog: Option<SharedWatchdogStatus>,
    state_root: Option<PathBuf>,
    stop: &'a AtomicBool,
}

/// The per-connection identity and stop inputs.
#[derive(Clone, Copy)]
struct ConnectionInputs<'a> {
    token: &'a Token,
    approval: &'a ApprovalSecret,
    info: &'a ServerInfo,
    stop: &'a AtomicBool,
}

/// Serve one connection with a shared input runtime too.
///
/// # Errors
///
/// Return [`ServerError::Io`] when a socket mode cannot be changed.
fn serve_with_registry_input(
    stream: UnixStream,
    token: &Token,
    approval: &ApprovalSecret,
    apps: &impl HandlerPlatform,
    info: &ServerInfo,
    out: &mut impl Write,
    shared: ConnectionShared<'_>,
) -> Result<(), ServerError> {
    let ConnectionShared {
        system_state,
        preview,
        recording,
        input,
        menu_owners,
        peer_tier,
        watchdog,
        state_root,
        stop,
    } = shared;
    let mut state = EngineState::with_shared_input(system_state, preview, input)
        .with_menu_owners(menu_owners)
        .with_peer_tier(peer_tier)
        .with_watchdog(watchdog)
        .with_recording(recording);
    if let Some(root) = state_root {
        state = state.with_state_root(root);
    }
    serve_with_state(
        stream,
        ConnectionInputs {
            token,
            approval,
            info,
            stop,
        },
        apps,
        out,
        state,
    )
}

/// Serve one connection with prepared per-connection state.
///
/// # Errors
///
/// Return [`ServerError::Io`] when a socket mode cannot be changed.
fn serve_with_state(
    stream: UnixStream,
    inputs: ConnectionInputs<'_>,
    apps: &impl HandlerPlatform,
    out: &mut impl Write,
    mut state: EngineState,
) -> Result<(), ServerError> {
    let ConnectionInputs {
        token,
        approval,
        info,
        stop,
    } = inputs;
    // macOS rejects SO_RCVTIMEO with EINVAL once the peer has closed; the read
    // then returns end-of-stream at once, so the timeout is best-effort.
    let _ = stream.set_read_timeout(Some(CONNECTION_READ_TIMEOUT));
    let writer_stream = stream.try_clone().map_err(ServerError::from_io)?;
    let send_lock = ConnectionSendLock::new(writer_stream);
    let mut connection = Connection::new(stream);
    let mut session =
        dispatch::Session::new(token.as_bytes(), info).with_approval_secret(approval.clone());
    let result = serve_frames(
        &mut connection,
        &mut session,
        apps,
        &mut state,
        &send_lock,
        out,
        stop,
    );
    let owner = session.subscription_owner();
    drop(state.system_state.lock().release_owner(&owner));
    let clock = dispatch::platform_clock(apps);
    {
        let mut owners = state.menu_owners.lock();
        session.release_menu_owner(&mut owners);
    }
    let lines = connection.close_with_clock(session.pending_mut(), clock);
    for line in lines {
        out.write_all(line.as_bytes())
            .map_err(ServerError::from_io)?;
        out.flush().map_err(ServerError::from_io)?;
    }
    result
}

fn serve_frames<P: HandlerPlatform>(
    connection: &mut Connection<UnixStream>,
    session: &mut dispatch::Session,
    apps: &P,
    state: &mut EngineState,
    send_lock: &ConnectionSendLock,
    out: &mut impl Write,
    stop: &AtomicBool,
) -> Result<(), ServerError> {
    loop {
        let body = match connection.read_available() {
            Ok(ReadEvent::Frame(body)) => body,
            Ok(ReadEvent::Pending) => {
                if stop.load(Ordering::SeqCst) {
                    return Ok(());
                }
                continue;
            }
            Err(_) => return Ok(()),
        };
        let outcome = dispatch::handle_with_state(session, &body, apps, state);
        for line in &outcome.diagnostics {
            out.write_all(line.as_bytes())
                .map_err(ServerError::from_io)?;
            out.flush().map_err(ServerError::from_io)?;
        }
        let Some(reply) = outcome.reply else {
            if outcome.close {
                return Ok(());
            }
            continue;
        };
        let sent = send_lock.send(&reply)?;
        if let Err(SendError::Stalled) = sent {
            out.write_all(STALL_LINE.as_bytes())
                .map_err(ServerError::from_io)?;
            out.flush().map_err(ServerError::from_io)?;
            return Ok(());
        }
        if sent.is_err() {
            return Ok(());
        }
        if outcome.close {
            return Ok(());
        }
    }
}

/// Serialise framed socket writes for one connection.
struct ConnectionSendLock {
    writer: Mutex<UnixStream>,
}

impl ConnectionSendLock {
    /// Wrap one connection writer stream.
    fn new(writer: UnixStream) -> Self {
        Self {
            writer: Mutex::new(writer),
        }
    }

    /// Write one frame under the per-connection lock.
    fn send(&self, body: &[u8]) -> Result<Result<(), SendError>, ServerError> {
        let mut writer = lock_recovering(&self.writer);
        writer.set_nonblocking(true).map_err(ServerError::from_io)?;
        let sent = write_frame_with(
            |bytes| writer.write(bytes),
            || thread::sleep(SEND_RETRY_DELAY),
            body,
        );
        writer
            .set_nonblocking(false)
            .map_err(ServerError::from_io)?;
        Ok(sent)
    }
}

/// A typed server failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerError {
    /// The state path failed.
    Paths(PathsError),
    /// The runtime token failed.
    Token(TokenError),
    /// A socket operation failed.
    Io(io::ErrorKind),
    /// Another instance holds the single-instance lock.
    AlreadyRunning,
    /// Installing the SIGTERM or SIGINT handler failed with the given errno.
    Signals(i32),
}

impl ServerError {
    /// Map an I/O failure to its error kind.
    fn from_io(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

impl From<PathsError> for ServerError {
    fn from(error: PathsError) -> Self {
        Self::Paths(error)
    }
}

impl From<TokenError> for ServerError {
    fn from(error: TokenError) -> Self {
        Self::Token(error)
    }
}

impl fmt::Display for ServerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Paths(error) => write!(formatter, "the service state failed: {error}"),
            Self::Token(error) => write!(formatter, "the runtime token is invalid: {error}"),
            Self::Io(kind) => write!(formatter, "a server socket operation failed: {kind:?}"),
            Self::AlreadyRunning => formatter
                .write_str("already running: the single-instance lock is held by another instance"),
            Self::Signals(code) => {
                write!(
                    formatter,
                    "installing the shutdown signal handler failed: errno {code}"
                )
            }
        }
    }
}

impl std::error::Error for ServerError {}

#[cfg(test)]
mod tests;
