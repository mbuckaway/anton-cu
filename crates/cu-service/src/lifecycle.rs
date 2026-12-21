// SPDX-License-Identifier: LicenseRef-Proprietary

//! The single lifecycle hook seam (RT70) and hook composition (RT82).
//!
//! The server calls `on_startup` once after it binds and announces the socket,
//! and `on_shutdown` once during shutdown. The recording pipeline (RE8) fills
//! this seam; the default hook is a no-op. [`LifecycleHooks`] runs its member
//! hooks in startup order and in reverse order on shutdown, so the recording
//! recovery runs after bootstrap and its finalise runs before bootstrap.

use crate::recording::RecordingCoordinator;

/// The lifecycle events the server raises around the accept loop.
pub trait LifecycleHook {
    /// Handle the startup event after the socket is bound and announced.
    fn on_startup(&mut self);

    /// Handle the shutdown event after the connections stop and before the socket is removed.
    fn on_shutdown(&mut self);

    /// Return the recording coordinator shared with the server, when the hook owns one.
    fn recording_coordinator(&self) -> Option<RecordingCoordinator> {
        None
    }
}

/// The default no-op hook used until the recording pipeline lands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NoRecordingHook;

impl LifecycleHook for NoRecordingHook {
    fn on_startup(&mut self) {}

    fn on_shutdown(&mut self) {}
}

/// Run several lifecycle hooks in registration order on startup and reverse order on shutdown.
pub struct LifecycleHooks<'a> {
    hooks: Vec<Box<dyn LifecycleHook + 'a>>,
}

impl<'a> LifecycleHooks<'a> {
    /// Create an empty hook composition.
    #[must_use]
    pub fn new() -> Self {
        Self { hooks: Vec::new() }
    }

    /// Append one hook to the composition.
    #[must_use]
    pub fn with(mut self, hook: Box<dyn LifecycleHook + 'a>) -> Self {
        self.hooks.push(hook);
        self
    }

    /// Return the first member hook that owns a recording coordinator.
    #[must_use]
    pub fn recording_coordinator(&self) -> Option<RecordingCoordinator> {
        self.hooks
            .iter()
            .find_map(|hook| hook.recording_coordinator())
    }
}

impl Default for LifecycleHooks<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl LifecycleHook for LifecycleHooks<'_> {
    fn on_startup(&mut self) {
        for hook in &mut self.hooks {
            hook.on_startup();
        }
    }

    fn on_shutdown(&mut self) {
        for hook in self.hooks.iter_mut().rev() {
            hook.on_shutdown();
        }
    }

    fn recording_coordinator(&self) -> Option<RecordingCoordinator> {
        self.hooks
            .iter()
            .find_map(|hook| hook.recording_coordinator())
    }
}

#[cfg(test)]
mod tests;
