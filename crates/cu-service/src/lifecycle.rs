// SPDX-License-Identifier: LicenseRef-Proprietary

//! The single lifecycle hook seam (RT70).
//!
//! The server calls `on_startup` once after it binds and announces the socket,
//! and `on_shutdown` once during shutdown. The recording pipeline (RE8) fills
//! this seam; the default hook is a no-op.

/// The lifecycle events the server raises around the accept loop.
pub trait LifecycleHook {
    /// Handle the startup event after the socket is bound and announced.
    fn on_startup(&mut self);

    /// Handle the shutdown event after the connections stop and before the socket is removed.
    fn on_shutdown(&mut self);
}

/// The default no-op hook used until the recording pipeline lands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NoRecordingHook;

impl LifecycleHook for NoRecordingHook {
    fn on_startup(&mut self) {}

    fn on_shutdown(&mut self) {}
}

#[cfg(test)]
mod tests;
