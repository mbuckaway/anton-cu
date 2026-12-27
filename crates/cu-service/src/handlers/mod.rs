// SPDX-License-Identifier: LicenseRef-Proprietary

//! Engine-edge tool handlers and the control-panel pseudo-tool dispatch.

pub mod activate_window;
pub mod click;
#[cfg(feature = "debug-tap")]
pub mod debug_tap;
pub mod drag;
pub mod drag_paths;
pub mod get_app_state;
pub mod get_window;
pub mod get_window_state;
pub mod launch_app;
pub mod list_apps;
pub mod list_windows;
pub mod paste;
pub mod press_key;
pub mod scroll;
pub mod secondary_action;
pub mod select_text;
pub mod set_value;
pub mod system_state;
pub mod type_text;

mod support;
pub use support::SharedInputState;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::input::context_menu::ContextMenuRecovery;
#[cfg(feature = "debug-tap")]
use cu_core::input::debug_tap::DebugTapHost;
use cu_core::input::drag::DragHost;
use cu_core::input::drag_paths::DragPathsHost;
use cu_core::input::paste::PasteHost;
use cu_core::input::pending_writes::PendingEditorWrites;
use cu_core::input::press_key::PressKeyHost;
use cu_core::input::scroll::ScrollHost;
use cu_core::input::secondary_action::SecondaryActionHost;
use cu_core::input::select_text::SelectTextHost;
use cu_core::input::set_value::SetValueHost;
use cu_core::input::type_text::TypeTextHost;
use cu_core::observation::snapshot::store::ObservedSnapshotStore;
use cu_core::platform::{
    Capture, EventBoundary, ObservationProvider, Permissions, ProcessAndWindows,
};
use cu_core::record::secure_input::SecureInputProbe;
use cu_core::record::source::RecordingSource;
use cu_core::tools::activate_window::WindowBindings;
use cu_core::tools::control_panel;
use cu_core::tools::registry::{self, ToolTag};
use cu_core::tools::system_state::{
    Registry as SystemStateRegistry, SubscriptionOwner, get_reply, unsubscribe_reply,
};
use cu_core::uds::menu::SharedMenuOwners;
use cu_macos::codesign::PeerTier;
use serde_json::{Map, Value, json};

/// The platform capabilities that the handlers may use.
pub trait HandlerPlatform: ProcessAndWindows {
    /// Return the accessibility observation provider, when wired.
    fn observation(&self) -> Option<&dyn ObservationProvider> {
        None
    }

    /// Return the permission probe, when wired.
    fn permissions(&self) -> Option<&dyn Permissions> {
        None
    }

    /// Return the TCC permission runtime, when wired.
    fn permission_runtime(&self) -> Option<&cu_macos::permissions::PermissionRuntime> {
        None
    }

    /// Return the monotonic clock, when wired.
    fn clock(&self) -> Option<&dyn Clock> {
        None
    }

    /// Return an owned clock for the shared recording coordinator, when wired.
    fn recording_clock(&self) -> Option<Arc<dyn Clock + Send + Sync>> {
        None
    }

    /// Return the live recording capture source, when wired.
    fn recording_source(&self) -> Option<Box<dyn RecordingSource + Send>> {
        None
    }

    /// Return the send-capable capture seam for the preview producer, when wired.
    fn recording_capture(&self) -> Option<Arc<dyn Capture + Send + Sync>> {
        None
    }

    /// Return the secure-input probe, when wired.
    fn secure_input_probe(&self) -> Option<Arc<dyn SecureInputProbe>> {
        None
    }

    /// Build the shared recording coordinator over the wired platform seams.
    fn recording_coordinator(
        &self,
        root: PathBuf,
    ) -> Option<cu_service::recording::RecordingCoordinator> {
        let clock = self.recording_clock()?;
        let mut options = cu_service::recording::RecordingPipelineOptions::new();
        if let Some(source) = self.recording_source() {
            options = options.with_source(source);
        }
        if let Some(capture) = self.recording_capture() {
            options = options.with_capture(capture);
        }
        if let Some(probe) = self.secure_input_probe() {
            options = options.with_secure_input_probe(probe);
        }
        Some(cu_service::recording::RecordingCoordinator::with_pipeline(
            root, clock, options,
        ))
    }

    /// Read one environment variable through the shared configuration seam.
    fn env_value(&self, key: &str) -> Option<String> {
        cu_core::config::env_value(key)
    }

    /// Return the Safari admin seam for the real macOS platform.
    fn safari_admin(
        &self,
    ) -> Option<std::sync::Arc<dyn cu_service::admin::SafariAdmin + Send + Sync>> {
        None
    }

    /// Wait for `duration` between platform polls.
    fn sleep(&self, _duration: Duration) {}

    /// Return the screenshot capture seam, when wired.
    fn capture(&self) -> Option<Box<dyn Capture>> {
        None
    }

    /// Return the pid-scoped event boundary, when wired.
    fn event_boundary(&self) -> Option<&dyn EventBoundary> {
        None
    }

    /// Return the `type_text` platform host, when wired.
    fn type_text_host(&self) -> Option<&dyn TypeTextHost> {
        None
    }

    /// Return the `press_key` platform host, when wired.
    fn press_key_host(&self) -> Option<&dyn PressKeyHost> {
        None
    }

    /// Return the `scroll` platform host, when wired.
    fn scroll_host(&self) -> Option<&dyn ScrollHost> {
        None
    }

    /// Return the `set_value` platform host, when wired.
    fn set_value_host(&self) -> Option<&dyn SetValueHost> {
        None
    }

    /// Return the `select_text` platform host, when wired.
    fn select_text_host(&self) -> Option<&dyn SelectTextHost> {
        None
    }

    /// Return the `perform_secondary_action` platform host, when wired.
    fn secondary_action_host(&self) -> Option<&dyn SecondaryActionHost> {
        None
    }

    /// Return the `paste` platform host, when wired.
    fn paste_host(&self) -> Option<&dyn PasteHost> {
        None
    }

    /// Return the `drag` platform host, when wired.
    fn drag_host(&self) -> Option<&dyn DragHost> {
        None
    }

    /// Return the `drag_paths` platform host, when wired.
    fn drag_paths_host(&self) -> Option<&dyn DragPathsHost> {
        None
    }

    /// Return the `debug_tap` platform host, when wired.
    #[cfg(feature = "debug-tap")]
    fn debug_tap_host(&self) -> Option<&dyn DebugTapHost> {
        None
    }

    /// Return the context-menu recovery seam, when wired.
    fn context_menu_recovery(&self) -> Option<&dyn ContextMenuRecovery> {
        None
    }

    /// Return the app launch date bits for `pid`, when measurable.
    fn launch_date_bits(&self, _pid: i32) -> Option<u64> {
        None
    }

    /// Return the shared pending-editor-write table for this platform, when wired.
    fn pending_editor_writes(&self) -> Option<Arc<Mutex<PendingEditorWrites>>> {
        None
    }
}

impl HandlerPlatform for cu_macos::apps::MacApps {
    fn observation(&self) -> Option<&dyn ObservationProvider> {
        Some(self)
    }

    fn permissions(&self) -> Option<&dyn Permissions> {
        Some(self)
    }

    fn permission_runtime(&self) -> Option<&cu_macos::permissions::PermissionRuntime> {
        Some(cu_macos::apps::MacApps::permission_runtime(self))
    }

    fn clock(&self) -> Option<&dyn Clock> {
        Some(self)
    }

    fn recording_clock(&self) -> Option<Arc<dyn Clock + Send + Sync>> {
        Some(Arc::new(self.clone()))
    }

    fn recording_source(&self) -> Option<Box<dyn RecordingSource + Send>> {
        Some(Box::new(
            cu_macos::record::MacCaptureSource::with_observed_pid(
                ProcessAndWindows::frontmost_pid(self),
            ),
        ))
    }

    fn recording_capture(&self) -> Option<Arc<dyn Capture + Send + Sync>> {
        Some(Arc::new(self.clone()))
    }

    fn secure_input_probe(&self) -> Option<Arc<dyn SecureInputProbe>> {
        Some(Arc::new(cu_macos::skylight::SystemSecureInputProbe::new()))
    }

    fn safari_admin(
        &self,
    ) -> Option<std::sync::Arc<dyn cu_service::admin::SafariAdmin + Send + Sync>> {
        Some(std::sync::Arc::new(
            cu_service::admin::SystemSafariAdmin::for_home(self.home()),
        ))
    }

    fn sleep(&self, duration: Duration) {
        cu_macos::apps::MacApps::sleep(self, duration);
    }

    fn capture(&self) -> Option<Box<dyn Capture>> {
        Some(Box::new(self.clone()))
    }

    fn event_boundary(&self) -> Option<&dyn EventBoundary> {
        static MAC_INPUT: cu_macos::input::MacInput = cu_macos::input::MacInput::new();
        Some(&MAC_INPUT)
    }

    fn type_text_host(&self) -> Option<&dyn TypeTextHost> {
        static HOST: OnceLock<cu_macos::input::type_text::MacTypeTextHost> = OnceLock::new();
        Some(HOST.get_or_init(cu_macos::input::type_text::MacTypeTextHost::system))
    }

    fn press_key_host(&self) -> Option<&dyn PressKeyHost> {
        static HOST: OnceLock<cu_macos::input::key_batch::MacPressKeyHost> = OnceLock::new();
        Some(HOST.get_or_init(cu_macos::input::key_batch::MacPressKeyHost::system))
    }

    fn scroll_host(&self) -> Option<&dyn ScrollHost> {
        static HOST: OnceLock<cu_macos::input::scroll::MacScrollHost> = OnceLock::new();
        Some(HOST.get_or_init(cu_macos::input::scroll::MacScrollHost::system))
    }

    fn set_value_host(&self) -> Option<&dyn SetValueHost> {
        static HOST: OnceLock<cu_macos::input::set_value::MacSetValueHost> = OnceLock::new();
        Some(HOST.get_or_init(cu_macos::input::set_value::MacSetValueHost::system))
    }

    fn select_text_host(&self) -> Option<&dyn SelectTextHost> {
        static HOST: OnceLock<cu_macos::input::select_text::MacSelectTextHost> = OnceLock::new();
        Some(HOST.get_or_init(cu_macos::input::select_text::MacSelectTextHost::system))
    }

    fn secondary_action_host(&self) -> Option<&dyn SecondaryActionHost> {
        Some(cu_macos::apps::MacApps::secondary_action_host_ref(self))
    }

    fn pending_editor_writes(&self) -> Option<Arc<Mutex<PendingEditorWrites>>> {
        Some(cu_macos::apps::MacApps::pending_writes_table(self))
    }

    fn paste_host(&self) -> Option<&dyn PasteHost> {
        static HOST: OnceLock<cu_macos::input::paste_deliver::MacPasteHost> = OnceLock::new();
        Some(HOST.get_or_init(cu_macos::input::paste_deliver::MacPasteHost::system))
    }

    fn drag_host(&self) -> Option<&dyn DragHost> {
        static HOST: OnceLock<cu_macos::input::drag_deliver::MacDragHost> = OnceLock::new();
        Some(HOST.get_or_init(cu_macos::input::drag_deliver::MacDragHost::system))
    }

    fn drag_paths_host(&self) -> Option<&dyn DragPathsHost> {
        static HOST: OnceLock<cu_macos::input::drag_paths_deliver::MacDragPathsHost> =
            OnceLock::new();
        Some(HOST.get_or_init(cu_macos::input::drag_paths_deliver::MacDragPathsHost::system))
    }

    #[cfg(feature = "debug-tap")]
    fn debug_tap_host(&self) -> Option<&dyn DebugTapHost> {
        static HOST: OnceLock<cu_macos::input::debug_tap::MacDebugTap> = OnceLock::new();
        Some(HOST.get_or_init(cu_macos::input::debug_tap::MacDebugTap::system))
    }

    fn context_menu_recovery(&self) -> Option<&dyn ContextMenuRecovery> {
        static RECOVERY: OnceLock<cu_macos::ctxmenu::MacContextMenuRecovery> = OnceLock::new();
        Some(RECOVERY.get_or_init(cu_macos::ctxmenu::system_recovery))
    }

    fn launch_date_bits(&self, pid: i32) -> Option<u64> {
        cu_macos::apps::MacApps::launch_date_bits(self, pid)
    }
}

#[cfg(test)]
impl HandlerPlatform for cu_core::platform::MockProcessAndWindows {}

#[cfg(test)]
impl HandlerPlatform for cu_core::test_platform::TestPlatform {
    fn observation(&self) -> Option<&dyn ObservationProvider> {
        Some(self)
    }

    fn permissions(&self) -> Option<&dyn Permissions> {
        Some(self)
    }

    fn clock(&self) -> Option<&dyn Clock> {
        Some(self)
    }

    fn recording_clock(&self) -> Option<Arc<dyn Clock + Send + Sync>> {
        Some(Arc::new(*self))
    }

    fn recording_capture(&self) -> Option<Arc<dyn Capture + Send + Sync>> {
        Some(Arc::new(*self))
    }

    fn capture(&self) -> Option<Box<dyn Capture>> {
        Some(Box::new(*self))
    }

    fn event_boundary(&self) -> Option<&dyn EventBoundary> {
        Some(self)
    }

    fn type_text_host(&self) -> Option<&dyn TypeTextHost> {
        Some(self)
    }

    fn press_key_host(&self) -> Option<&dyn PressKeyHost> {
        Some(self)
    }

    fn scroll_host(&self) -> Option<&dyn ScrollHost> {
        Some(self)
    }

    fn set_value_host(&self) -> Option<&dyn SetValueHost> {
        Some(self)
    }

    fn select_text_host(&self) -> Option<&dyn SelectTextHost> {
        Some(self)
    }

    fn secondary_action_host(&self) -> Option<&dyn SecondaryActionHost> {
        Some(self)
    }

    fn paste_host(&self) -> Option<&dyn PasteHost> {
        Some(self)
    }

    fn drag_host(&self) -> Option<&dyn DragHost> {
        Some(self)
    }

    fn drag_paths_host(&self) -> Option<&dyn DragPathsHost> {
        Some(self)
    }

    fn context_menu_recovery(&self) -> Option<&dyn ContextMenuRecovery> {
        Some(self)
    }

    fn launch_date_bits(&self, _pid: i32) -> Option<u64> {
        Some(0)
    }
}

/// Process-wide system-state subscription registry shared by connections.
#[derive(Debug, Clone, Default)]
pub struct SharedSystemStateRegistry {
    inner: Arc<Mutex<SystemStateRegistry>>,
}

impl SharedSystemStateRegistry {
    /// Create an empty shared registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a shared registry with explicit capacities for tests.
    #[cfg(test)]
    #[must_use]
    pub fn with_capacities(max_subscriptions: usize, max_subscribers: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(SystemStateRegistry::with_capacities(
                max_subscriptions,
                max_subscribers,
            ))),
        }
    }

    /// Lock the registry, recovering from a poisoned lock.
    pub fn lock(&self) -> MutexGuard<'_, SystemStateRegistry> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Return true when another thread holds the registry lock.
    #[cfg(test)]
    #[must_use]
    pub fn is_locked(&self) -> bool {
        matches!(
            self.inner.try_lock(),
            Err(std::sync::TryLockError::WouldBlock)
        )
    }
}

/// Per-connection memory-only observation and activation state.
#[derive(Debug, Default)]
pub struct EngineState {
    /// The observed snapshot store.
    pub snapshots: ObservedSnapshotStore,
    /// The pid-keyed activation window bindings.
    pub bindings: WindowBindings,
    /// The shared system-state subscription registry.
    pub system_state: SharedSystemStateRegistry,
    /// The shared memory-only preview frame store (RE3 RT34).
    pub preview: cu_service::admin::PreviewStore,
    /// The shared pending-write table and burst cache across connections.
    pub input: SharedInputState,
    /// The shared menu-owner registry for the runtime server.
    pub menu_owners: SharedMenuOwners,
    /// The evaluated authorization tier of the connection peer.
    pub peer_tier: PeerTier,
    /// The shared watchdog status provider, when the server wired one.
    pub watchdog: Option<cu_service::watchdog::SharedWatchdogStatus>,
    /// The state root that holds `desktop-access.json`, when wired.
    pub state_root: Option<PathBuf>,
    /// The shared recording coordinator, when the server wired one (RE8 RT75).
    pub recording: Option<cu_service::recording::RecordingCoordinator>,
}

impl EngineState {
    /// Create per-connection state that shares `system_state` with other connections.
    #[cfg(test)]
    #[must_use]
    pub fn with_system_state(system_state: SharedSystemStateRegistry) -> Self {
        Self::with_shared(system_state, cu_service::admin::PreviewStore::new())
    }

    /// Create per-connection state that shares both `system_state` and `preview`.
    #[cfg(test)]
    #[must_use]
    pub fn with_shared(
        system_state: SharedSystemStateRegistry,
        preview: cu_service::admin::PreviewStore,
    ) -> Self {
        Self::with_shared_input(system_state, preview, SharedInputState::new())
    }

    /// Create per-connection state that shares the input runtime too.
    #[must_use]
    pub fn with_shared_input(
        system_state: SharedSystemStateRegistry,
        preview: cu_service::admin::PreviewStore,
        input: SharedInputState,
    ) -> Self {
        Self {
            snapshots: ObservedSnapshotStore::default(),
            bindings: WindowBindings::default(),
            system_state,
            preview,
            input,
            menu_owners: SharedMenuOwners::new(),
            peer_tier: PeerTier::Tool,
            watchdog: None,
            state_root: None,
            recording: None,
        }
    }

    /// Share the server's menu-owner registry with this connection state.
    #[must_use]
    pub fn with_menu_owners(mut self, menu_owners: SharedMenuOwners) -> Self {
        self.menu_owners = menu_owners;
        self
    }

    /// Set the evaluated peer tier for this connection.
    #[must_use]
    pub fn with_peer_tier(mut self, peer_tier: PeerTier) -> Self {
        self.peer_tier = peer_tier;
        self
    }

    /// Attach the shared watchdog status provider.
    #[must_use]
    pub fn with_watchdog(
        mut self,
        watchdog: Option<cu_service::watchdog::SharedWatchdogStatus>,
    ) -> Self {
        self.watchdog = watchdog;
        self
    }

    /// Set the state root that holds `desktop-access.json`.
    #[must_use]
    pub fn with_state_root(mut self, state_root: PathBuf) -> Self {
        self.state_root = Some(state_root);
        self
    }

    /// Attach the shared recording coordinator.
    #[must_use]
    pub fn with_recording(
        mut self,
        recording: Option<cu_service::recording::RecordingCoordinator>,
    ) -> Self {
        self.recording = recording;
        self
    }
}

/// Return the single reply for one of the two `control_panel.*` pseudo-tools.
///
/// The name is compared as raw bytes before any JSON parse. Any other tool
/// returns `None`.
#[must_use]
pub fn pseudo_tool_reply(tool: &[u8]) -> Option<&'static [u8]> {
    if control_panel::is_open(tool) || control_panel::is_open_bu(tool) {
        Some(control_panel::OK_REPLY)
    } else {
        None
    }
}

/// Dispatch one engine-edge tool name to its handler with connection state.
///
/// Pseudo-tools are checked before the argument object is read.
#[cfg(test)]
#[must_use]
pub fn dispatch<P: HandlerPlatform>(
    tool: &str,
    arguments: &Map<String, Value>,
    platform: &P,
    state: &mut EngineState,
) -> Option<Value> {
    dispatch_for_owner(
        tool,
        arguments,
        platform,
        state,
        &SubscriptionOwner::default(),
    )
}

/// Dispatch one engine-edge tool name with an explicit subscription owner.
///
/// Pseudo-tools are checked before the argument object is read.
#[must_use]
pub fn dispatch_for_owner<P: HandlerPlatform>(
    tool: &str,
    arguments: &Map<String, Value>,
    platform: &P,
    state: &mut EngineState,
    owner: &SubscriptionOwner,
) -> Option<Value> {
    if pseudo_tool_reply(tool.as_bytes()).is_some() {
        return Some(json!({"ok": true}));
    }
    let tag = match registry::resolve_active(tool) {
        Ok(tag) => tag,
        Err(error) => {
            return Some(json!({
                "ok": false,
                "error": error.to_string(),
            }));
        }
    };
    match tag {
        ToolTag::ListApps => Some(list_apps::handle(platform, arguments)),
        ToolTag::ListWindows => Some(list_windows::handle(platform, arguments)),
        ToolTag::GetWindow => Some(get_window::handle(platform, arguments)),
        ToolTag::GetAppState => Some(get_app_state::handle(
            platform,
            arguments,
            &mut state.snapshots,
        )),
        ToolTag::GetWindowState => Some(get_window_state::handle(
            platform,
            arguments,
            &mut state.snapshots,
        )),
        ToolTag::LaunchApp => Some(launch_app::handle(platform, arguments)),
        ToolTag::ActivateWindow => Some(activate_window::handle(
            platform,
            arguments,
            &mut state.bindings,
        )),
        ToolTag::Click => Some(click::handle(platform, arguments, state)),
        ToolTag::TypeText => Some(type_text::handle(platform, arguments, state)),
        ToolTag::PressKey => Some(press_key::handle(platform, arguments, state)),
        ToolTag::Scroll => Some(scroll::handle(platform, arguments, state)),
        ToolTag::SetValue => Some(set_value::handle(platform, arguments, state)),
        ToolTag::PerformSecondaryAction => {
            Some(secondary_action::handle(platform, arguments, state))
        }
        ToolTag::SelectText => Some(select_text::handle(platform, arguments, state)),
        ToolTag::Paste => Some(paste::handle(platform, arguments, state)),
        ToolTag::Drag => Some(drag::handle(platform, arguments, state)),
        ToolTag::SubscribeSystemState => Some(system_state::handle(
            platform,
            arguments,
            owner,
            &state.system_state,
        )),
        ToolTag::GetSystemState => {
            let registry = state.system_state.lock();
            Some(get_reply(&registry, owner, arguments))
        }
        ToolTag::UnsubscribeSystemState => {
            let mut registry = state.system_state.lock();
            Some(unsubscribe_reply(&mut registry, owner, arguments))
        }
        ToolTag::DragPaths => Some(drag_paths::handle(platform, arguments, state)),
        #[cfg(feature = "debug-tap")]
        ToolTag::DebugTap => Some(debug_tap::handle(platform, arguments)),
        #[cfg(not(feature = "debug-tap"))]
        ToolTag::DebugTap => None,
    }
}

#[cfg(test)]
mod tests;
