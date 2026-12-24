// SPDX-License-Identifier: LicenseRef-Proprietary

//! The versioned state envelopes, atomic writes and desktop-access gate.
//!
//! `desktop-access.json` and `settings.json` use a versioned envelope. Every
//! write takes an exclusive sibling lock, writes a unique `0600` temporary
//! file in the same directory, then renames it over the target. A failed
//! rename leaves the previous file intact.

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::paths::FILE_MODE;
use crate::record::limit::DEFAULT_RECORDING_LIMIT_SECS;

/// The desktop-access file name under the state root.
pub const DESKTOP_ACCESS_FILE: &str = "desktop-access.json";

/// The settings file name under the state root.
pub const SETTINGS_FILE: &str = "settings.json";

/// The supported desktop-access envelope version.
pub const DESKTOP_ACCESS_VERSION: u32 = 1;

/// The supported settings envelope version.
pub const SETTINGS_VERSION: u32 = 1;

/// The default launch-at-login value when the key is absent.
pub const DEFAULT_LAUNCH_AT_LOGIN: bool = true;

/// The default menu-bar icon when the key is absent.
pub const DEFAULT_MENU_BAR_ICON: &str = "shield";

/// The allowed menu-bar icon names.
pub const MENU_BAR_ICONS: [&str; 3] = ["a-mark", "shield", "grid"];

/// The suffix of the exclusive lock file next to a state file.
const LOCK_SUFFIX: &str = ".lock";

/// The next unique temporary file nonce.
static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

/// The number of temporary-file nonce attempts before giving up.
const TEMP_CREATE_ATTEMPTS: usize = 8;

/// A versioned state envelope that parses in one serde pass.
pub trait Versioned: DeserializeOwned {
    /// Return the envelope version.
    fn version(&self) -> u32;
}

/// The versioned desktop-access envelope.
///
/// `enabled` is the persisted target boolean and defaults to enabled on a
/// fresh install. `updated_at` is Unix-epoch seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesktopAccessFile {
    /// The envelope version.
    pub version: u32,
    /// Whether desktop-driving tools are allowed.
    pub enabled: bool,
    /// The last change time in Unix-epoch seconds.
    pub updated_at: u64,
}

impl Default for DesktopAccessFile {
    fn default() -> Self {
        Self {
            version: DESKTOP_ACCESS_VERSION,
            enabled: true,
            updated_at: 0,
        }
    }
}

impl Versioned for DesktopAccessFile {
    fn version(&self) -> u32 {
        self.version
    }
}

/// The versioned settings envelope.
///
/// `recording_limit_s` is the optional recording limit in seconds (OPEN-4).
/// An absent key uses the 1800 s default. `launch_at_login` defaults to true
/// and `menu_bar_icon` defaults to `shield` when their keys are absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsFile {
    /// The envelope version.
    pub version: u32,
    /// The recording limit in seconds, absent when the default applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_limit_s: Option<u64>,
    /// Whether the app starts at login, absent when the default applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_at_login: Option<bool>,
    /// The menu-bar icon name, absent when the default applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_bar_icon: Option<String>,
}

impl Default for SettingsFile {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            recording_limit_s: None,
            launch_at_login: None,
            menu_bar_icon: None,
        }
    }
}

impl SettingsFile {
    /// Return the recording limit, defaulting to 1800 s when the key is absent.
    #[must_use]
    pub fn recording_limit(&self) -> Duration {
        Duration::from_secs(self.effective_recording_limit_s())
    }

    /// Return the effective recording limit in seconds.
    #[must_use]
    pub fn effective_recording_limit_s(&self) -> u64 {
        self.recording_limit_s
            .unwrap_or(DEFAULT_RECORDING_LIMIT_SECS)
    }

    /// Return the effective launch-at-login value, defaulting to true.
    #[must_use]
    pub fn effective_launch_at_login(&self) -> bool {
        self.launch_at_login.unwrap_or(DEFAULT_LAUNCH_AT_LOGIN)
    }

    /// Return the effective menu-bar icon, defaulting to `shield`.
    ///
    /// A stored value outside the allow-list is returned verbatim so the
    /// shell can report it; only an absent key uses the default.
    #[must_use]
    pub fn effective_menu_bar_icon(&self) -> &str {
        self.menu_bar_icon
            .as_deref()
            .unwrap_or(DEFAULT_MENU_BAR_ICON)
    }
}

/// Return whether `icon` is in the menu-bar icon allow-list.
#[must_use]
pub fn is_valid_menu_bar_icon(icon: &str) -> bool {
    MENU_BAR_ICONS.contains(&icon)
}

impl Versioned for SettingsFile {
    fn version(&self) -> u32 {
        self.version
    }
}

/// A typed state-file failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessError {
    /// The file holds a version other than the supported version.
    VersionMismatch {
        /// The version found in the file.
        found: u32,
    },
    /// The atomic rename failed and the previous file stayed intact.
    RenameFailed(io::ErrorKind),
    /// The exclusive write lock file already exists.
    LockHeld,
    /// A filesystem operation failed.
    Io(io::ErrorKind),
    /// The file is not valid versioned JSON.
    Json,
}

impl fmt::Display for AccessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VersionMismatch { found } => write!(
                formatter,
                "the state file version is {found}, not the supported version"
            ),
            Self::RenameFailed(kind) => {
                write!(formatter, "the atomic rename failed: {kind:?}")
            }
            Self::LockHeld => formatter.write_str("the state file lock is held"),
            Self::Io(kind) => write!(formatter, "a state file operation failed: {kind:?}"),
            Self::Json => formatter.write_str("the state file is not valid JSON"),
        }
    }
}

impl std::error::Error for AccessError {}

/// Read a versioned JSON file and check its `version` field.
///
/// # Errors
///
/// Return [`AccessError::Io`] when the read fails, [`AccessError::Json`] when
/// the bytes are not a versioned JSON object of type `T`, and
/// [`AccessError::VersionMismatch`] when `version` is not `supported`.
pub fn read_json_versioned<T: Versioned>(path: &Path, supported: u32) -> Result<T, AccessError> {
    let bytes = fs::read(path).map_err(io_error)?;
    let value: T = serde_json::from_slice(&bytes).map_err(|_| AccessError::Json)?;
    let found = value.version();
    if found != supported {
        return Err(AccessError::VersionMismatch { found });
    }
    Ok(value)
}

/// Read the versioned `settings.json` envelope, or return the defaults when absent.
///
/// This is the declared settings read accessor: the `settings.get` and
/// `settings.set` admin ops and the recording coordinator all read through it,
/// so no module parses `settings.json` on its own. A malformed or
/// version-mismatched file is an error and is never rewritten.
///
/// # Errors
///
/// Return [`AccessError::Io`] when the read fails, [`AccessError::Json`] when
/// the bytes are not a versioned settings object, and
/// [`AccessError::VersionMismatch`] when the envelope version is not
/// [`SETTINGS_VERSION`].
pub fn read_settings(path: &Path) -> Result<SettingsFile, AccessError> {
    read_json_or_default::<SettingsFile>(path, SETTINGS_VERSION)
}

/// Read a versioned JSON file, or return the default when the file is absent.
///
/// A malformed file is an error and is never rewritten.
///
/// # Errors
///
/// Return the [`read_json_versioned`] error for an existing file, and
/// [`AccessError::Io`] for a read error other than `NotFound`.
pub fn read_json_or_default<T: Versioned + Default>(
    path: &Path,
    supported: u32,
) -> Result<T, AccessError> {
    match read_json_versioned(path, supported) {
        Ok(value) => Ok(value),
        Err(AccessError::Io(io::ErrorKind::NotFound)) => Ok(T::default()),
        Err(error) => Err(error),
    }
}

/// Write a versioned JSON envelope atomically.
///
/// The function takes the sibling lock file `<name>.lock`, checks that an
/// existing file carries the same `version`, writes a unique `0600` temporary
/// file in the same directory, then renames it over `path`. It removes the
/// temporary file and the lock on every exit.
///
/// # Errors
///
/// Return [`AccessError::Json`] when `value` has no `version` field, cannot be
/// serialized, or the existing file is malformed; [`AccessError::VersionMismatch`]
/// when the existing file has another version; [`AccessError::LockHeld`] when
/// the lock file exists; [`AccessError::RenameFailed`] when the rename fails;
/// and [`AccessError::Io`] for another filesystem failure.
pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), AccessError> {
    atomic_write_json_with(path, value, &|_| Ok(()))
}

fn atomic_write_json_with<T: Serialize>(
    path: &Path,
    value: &T,
    before_rename: &dyn Fn(&Path) -> io::Result<()>,
) -> Result<(), AccessError> {
    let json = serde_json::to_value(value).map_err(|_| AccessError::Json)?;
    let version = version_of(&json)?;
    let _lock = WriteLock::acquire(path)?;
    let existing = existing_version(path)?;
    if let Some(found) = existing {
        if found != version {
            return Err(AccessError::VersionMismatch { found });
        }
    }
    let bytes = json.to_string().into_bytes();
    write_and_rename(path, &bytes, before_rename)
}

/// Return whether a tool drives the desktop and needs desktop access.
///
/// Desktop-driving tools return `true`. Observation tools and unknown names
/// return `false`, because the dispatcher never routes an unknown name.
#[must_use]
pub fn tool_requires_desktop_access(tool: &str) -> bool {
    matches!(
        tool,
        "launch_app"
            | "activate_window"
            | "click"
            | "type_text"
            | "press_key"
            | "scroll"
            | "set_value"
            | "perform_secondary_action"
            | "select_text"
            | "paste"
            | "drag"
            | "drag_paths"
            | "debug_tap"
    )
}

/// Map an I/O failure to the state-file error.
fn io_error(error: io::Error) -> AccessError {
    AccessError::Io(error.kind())
}

/// Read the `version` field of a JSON value.
fn version_of(value: &Value) -> Result<u32, AccessError> {
    let found = value
        .get("version")
        .and_then(Value::as_u64)
        .and_then(|found| u32::try_from(found).ok())
        .ok_or(AccessError::Json)?;
    Ok(found)
}

/// Read the version of an existing file, or `None` when it is absent.
fn existing_version(path: &Path) -> Result<Option<u32>, AccessError> {
    match fs::read(path) {
        Ok(bytes) => {
            let value: Value = serde_json::from_slice(&bytes).map_err(|_| AccessError::Json)?;
            version_of(&value).map(Some)
        }
        Err(error) => match error.kind() {
            io::ErrorKind::NotFound => Ok(None),
            kind => Err(AccessError::Io(kind)),
        },
    }
}

/// Split a target path into its parent directory and file name.
fn parent_and_name(path: &Path) -> Result<(&Path, &OsStr), AccessError> {
    let parent = path
        .parent()
        .ok_or(AccessError::Io(io::ErrorKind::InvalidInput))?;
    let name = path
        .file_name()
        .ok_or(AccessError::Io(io::ErrorKind::InvalidInput))?;
    Ok((parent, name))
}

/// Return the sibling lock path for a target path.
fn sibling_lock_path(path: &Path) -> Result<PathBuf, AccessError> {
    let (parent, name) = parent_and_name(path)?;
    let mut lock_name = name.to_os_string();
    lock_name.push(LOCK_SUFFIX);
    Ok(parent.join(lock_name))
}

/// Return the unique temporary path for a target path and nonce.
fn temp_candidate(path: &Path, nonce: u64) -> Result<PathBuf, AccessError> {
    let (parent, name) = parent_and_name(path)?;
    Ok(parent.join(format!(
        ".{}.{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id(),
        nonce
    )))
}

/// Create a new unique temporary file with mode 0600, retrying a nonce collision.
fn create_temp(path: &Path) -> Result<(PathBuf, File), AccessError> {
    create_temp_with(path, || NEXT_TEMP.fetch_add(1, Ordering::SeqCst))
}

/// Create a temporary file over up to [`TEMP_CREATE_ATTEMPTS`] nonces.
fn create_temp_with(
    path: &Path,
    mut next_nonce: impl FnMut() -> u64,
) -> Result<(PathBuf, File), AccessError> {
    for _ in 0..TEMP_CREATE_ATTEMPTS {
        let candidate = temp_candidate(path, next_nonce())?;
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(FILE_MODE)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(io_error(error)),
        }
    }
    Err(AccessError::Io(io::ErrorKind::AlreadyExists))
}

/// Write the bytes to a temporary file, call the hook, then rename into place.
fn write_and_rename(
    path: &Path,
    bytes: &[u8],
    before_rename: &dyn Fn(&Path) -> io::Result<()>,
) -> Result<(), AccessError> {
    let (temp_path, mut file) = create_temp(path)?;
    let mut temp = TempPath::new(temp_path);
    file.write_all(bytes).map_err(io_error)?;
    file.sync_all().map_err(io_error)?;
    drop(file);
    fs::set_permissions(temp.path(), fs::Permissions::from_mode(FILE_MODE)).map_err(io_error)?;
    before_rename(temp.path()).map_err(io_error)?;
    fs::rename(temp.path(), path).map_err(|error| AccessError::RenameFailed(error.kind()))?;
    temp.disarm();
    sync_parent_dir(path);
    Ok(())
}

/// Best-effort fsync of the parent directory so the rename survives a crash.
fn sync_parent_dir(path: &Path) {
    if let Some(parent) = path.parent() {
        if let Ok(directory) = File::open(parent) {
            let _ = directory.sync_all();
        }
    }
}

/// Remove a temporary file on drop unless the rename succeeded.
struct TempPath {
    path: PathBuf,
    keep: bool,
}

impl TempPath {
    /// Track a temporary file for cleanup.
    fn new(path: PathBuf) -> Self {
        Self { path, keep: false }
    }

    /// Return the temporary path.
    fn path(&self) -> &Path {
        &self.path
    }

    /// Keep the file after a successful rename.
    fn disarm(&mut self) {
        self.keep = true;
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// The exclusive sibling write lock, removed on drop.
struct WriteLock {
    path: PathBuf,
}

impl WriteLock {
    /// Create the lock file with the owner pid, reclaiming a stale lock once.
    fn acquire(target: &Path) -> Result<Self, AccessError> {
        let path = sibling_lock_path(target)?;
        match try_create_lock(&path) {
            Ok(()) => Ok(Self { path }),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if !stale_lock(&path) {
                    return Err(AccessError::LockHeld);
                }
                let _ = fs::remove_file(&path);
                match try_create_lock(&path) {
                    Ok(()) => Ok(Self { path }),
                    Err(retry) if retry.kind() == io::ErrorKind::AlreadyExists => {
                        Err(AccessError::LockHeld)
                    }
                    Err(retry) => Err(AccessError::Io(retry.kind())),
                }
            }
            Err(error) => Err(AccessError::Io(error.kind())),
        }
    }
}

/// Create the lock file and record the owner pid.
fn try_create_lock(path: &Path) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FILE_MODE)
        .open(path)?;
    let owner = std::process::id().to_string();
    if let Err(error) = file.write_all(owner.as_bytes()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(())
}

/// Return whether an existing lock file belongs to a dead process.
fn stale_lock(path: &Path) -> bool {
    let Ok(contents) = fs::read_to_string(path) else {
        return false;
    };
    let Some(pid) = parse_pid(&contents) else {
        return false;
    };
    !process_alive(pid)
}

/// Parse a positive decimal pid from the lock file contents.
fn parse_pid(contents: &str) -> Option<u32> {
    contents.trim().parse::<u32>().ok().filter(|pid| *pid > 0)
}

/// Return whether `pid` names a live process, without unsafe code.
fn process_alive(pid: u32) -> bool {
    let proc_root = Path::new("/proc");
    if proc_root.is_dir() {
        return proc_root.join(pid.to_string()).exists();
    }
    match Command::new("kill").arg("-0").arg(pid.to_string()).output() {
        Ok(output) if output.status.success() => true,
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr).to_lowercase();
            stderr.contains("not permitted")
        }
        Err(_) => false,
    }
}

impl Drop for WriteLock {
    fn drop(&mut self) {
        // Drop cannot report an error; a missing lock file is the goal state.
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests;
