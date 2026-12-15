// SPDX-License-Identifier: LicenseRef-Proprietary

//! The system accessibility reader and the live node provider.

use cu_core::observation::snapshot::AxSnapshot;
use cu_core::platform::{
    AppClassification, AxError, CaptureRequest, NodeAttrs, NodeRef, ObservationProvider,
    PlatformError,
};

use super::attrs::{AttributeMap, RawValue, build_node_attrs};

/// The per-call AX messaging timeout in seconds.
pub use cu_core::platform::AX_MESSAGING_TIMEOUT_SECONDS as MESSAGING_TIMEOUT_SECONDS;

/// Whether the live node provider sets the AX messaging timeout.
///
/// `fixtures/kimicu-0.7.10/ax/liveax-timeout.json` proves the 0.7.10
/// `AXTree.LiveAXProvider.attrs` contains no timeout call or 0.2 float immediate.
pub const LIVE_PROVIDER_SETS_MESSAGING_TIMEOUT: bool = false;

/// Whether the system reader sets the AX messaging timeout.
///
/// The same fixture proves `MacCapture.SystemAXReader.read` sets 0.2f
/// (`0x3e4ccccd`) before its reads.
pub const SYSTEM_READER_SETS_MESSAGING_TIMEOUT: bool = true;

/// Read raw attributes through the injected copy callbacks.
pub struct SystemAXReader<S, C, M> {
    set_timeout: S,
    copy_attribute: C,
    copy_attributes: M,
}

impl<S, C, M> std::fmt::Debug for SystemAXReader<S, C, M> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SystemAXReader")
            .finish_non_exhaustive()
    }
}

impl<S, C, M> SystemAXReader<S, C, M> {
    /// Create a system reader from the timeout and copy callbacks.
    #[must_use]
    pub fn new(set_timeout: S, copy_attribute: C, copy_attributes: M) -> Self {
        Self {
            set_timeout,
            copy_attribute,
            copy_attributes,
        }
    }

    /// Read the requested attributes for one element.
    ///
    /// Set the 0.2 s messaging timeout before every read. A one-name read uses
    /// `copy_attribute` and encodes a failure as [`RawValue::AxError`]. Any
    /// other count uses `copy_attributes` and drops the result on failure.
    pub fn read<E>(&self, element: &E, attributes: &[String]) -> Option<AttributeMap>
    where
        S: Fn(&E, f32),
        C: Fn(&E, &str) -> (i32, Option<RawValue>),
        M: Fn(&E, &[String]) -> Option<Vec<RawValue>>,
    {
        (self.set_timeout)(element, MESSAGING_TIMEOUT_SECONDS);
        match attributes {
            [name] => {
                let (status, value) = (self.copy_attribute)(element, name);
                if status == 0 {
                    let value = value?;
                    Some(single_entry_map(name, value))
                } else {
                    Some(single_entry_map(name, RawValue::AxError(status)))
                }
            }
            _ => {
                let values = (self.copy_attributes)(element, attributes)?;
                let mut map = AttributeMap::new();
                for (name, value) in attributes.iter().zip(values) {
                    map.insert(name, value);
                }
                Some(map)
            }
        }
    }
}

fn single_entry_map(name: &str, value: RawValue) -> AttributeMap {
    let mut map = AttributeMap::new();
    map.insert(name, value);
    map
}

/// Read live node attributes through bulk-copy and action-name callbacks.
pub struct LiveProvider<B, A> {
    bulk: B,
    actions: A,
    focus: Option<NodeRef>,
}

impl<B, A> std::fmt::Debug for LiveProvider<B, A> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LiveProvider")
            .field("focus", &self.focus)
            .finish_non_exhaustive()
    }
}

impl<B, A> LiveProvider<B, A> {
    /// Create a provider from the bulk-copy and action-name callbacks.
    #[must_use]
    pub fn new(bulk: B, actions: A) -> Self {
        Self {
            bulk,
            actions,
            focus: None,
        }
    }

    /// Create a provider with a known focused node for the focus fast path.
    #[must_use]
    pub fn with_focus(bulk: B, actions: A, focus: NodeRef) -> Self {
        Self {
            bulk,
            actions,
            focus: Some(focus),
        }
    }
}

impl<B, A> ObservationProvider for LiveProvider<B, A>
where
    B: Fn(&NodeRef) -> Option<AttributeMap>,
    A: Fn(&NodeRef) -> Option<Vec<String>>,
{
    fn read_node_attrs(&self, node: &NodeRef) -> Result<NodeAttrs, AxError> {
        let attributes = (self.bulk)(node).unwrap_or_default();
        let actions = (self.actions)(node).unwrap_or_default();
        let focus_matches = self.focus.map(|focus| focus == *node);
        Ok(build_node_attrs(&attributes, focus_matches, actions))
    }

    fn set_messaging_timeout(&self, _seconds: f32) {}

    fn classify_app(&self, _pid: i32) -> AppClassification {
        AppClassification::default()
    }

    fn prime_chromium_ax(&self, _pid: i32) {}

    fn acquire_monitor(&self, _pid: i32) -> Result<(), PlatformError> {
        Ok(())
    }

    fn capture_snapshot(&self, _request: &CaptureRequest) -> Result<AxSnapshot, PlatformError> {
        Err(PlatformError::Unavailable)
    }

    fn readback_capture(&self, _pid: i32, _window_id: Option<u32>) -> Result<(), PlatformError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
