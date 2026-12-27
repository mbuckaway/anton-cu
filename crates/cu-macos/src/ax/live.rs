// SPDX-License-Identifier: LicenseRef-Proprietary

//! The live accessibility observation delegate over injected platform seams.
//!
//! `LiveObservation` implements [`ObservationProvider`] for the macOS platform
//! layer. Every foreign call is reached through an [`AxSeams`] callback, so the
//! observation decisions are unit-tested with in-memory handles and the live
//! `MacApps` wiring is a thin closure adapter over [`crate::ffi`].

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use cu_core::clock::Clock;
use cu_core::observation::snapshot::{
    ActiveSurfaceMetadata, AxSnapshot, Bounds, WindowInfo, WindowRole,
};
use cu_core::platform::{
    AppClassification, AppLabel, AxError, CaptureRequest, NodeAttrs, NodeRef, ObservationProvider,
    PlatformError,
};

use super::TraversalBudget;
use super::attrs::{AttributeMap, BULK_ATTRIBUTE_NAMES, RawValue, build_node_attrs};
use super::chromium::{BundleInfoSource, classify_app_pid};
use super::read::SystemAXReader;
use super::traverse::walk_tree;
use crate::ffi::{AxElement, FfiError};

/// The default per-call AX messaging timeout in seconds.
const DEFAULT_TIMEOUT_SECONDS: f32 = super::read::MESSAGING_TIMEOUT_SECONDS;

/// Read the process monotonic uptime.
fn monotonic_now() -> Duration {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed()
}

type CreateAppFn<H> = dyn Fn(i32) -> Result<H, FfiError> + Send + Sync;
type SetTimeoutFn<H> = dyn Fn(&H, f32) -> Result<(), FfiError> + Send + Sync;
type CopyAttributeFn<H> = dyn Fn(&H, &str) -> (i32, Option<RawValue>) + Send + Sync;
type CopyAttributesFn<H> = dyn Fn(&H, &[String]) -> Option<Vec<RawValue>> + Send + Sync;
type CopyActionsFn<H> = dyn Fn(&H) -> Option<Vec<String>> + Send + Sync;
type CopyElementsFn<H> = dyn Fn(&H) -> Option<Vec<H>> + Send + Sync;
type WindowIdFn<H> = dyn Fn(&H) -> Option<u32> + Send + Sync;
type SameElementFn<H> = dyn Fn(&H, &H) -> bool + Send + Sync;
type AppLabelFn = dyn Fn(i32) -> Option<AppLabel> + Send + Sync;
type PrimeFn = dyn Fn(i32) -> Result<(), FfiError> + Send + Sync;
type MonitorFn = dyn Fn(i32) -> Result<(), PlatformError> + Send + Sync;
type ReadbackFn = dyn Fn(i32, Option<u32>) -> Result<(), PlatformError> + Send + Sync;
type NowFn = dyn Fn() -> Duration + Send + Sync;
type CancelledFn = dyn Fn() -> bool + Send + Sync;
type PublishSnapshotFn<H> = dyn Fn(i32, &[H], &[usize]) + Send + Sync;

/// Hold the injected callbacks that back [`LiveObservation`].
pub(crate) struct AxSeams<H> {
    /// Create the application element for a pid.
    pub(crate) create_application: Arc<CreateAppFn<H>>,
    /// Set the AX messaging timeout on an element.
    pub(crate) set_messaging_timeout: Arc<SetTimeoutFn<H>>,
    /// Single-attribute copy `(status, value)`.
    pub(crate) copy_attribute: Arc<CopyAttributeFn<H>>,
    /// Multi-attribute copy.
    pub(crate) copy_attributes: Arc<CopyAttributesFn<H>>,
    /// Action-name copy.
    pub(crate) copy_actions: Arc<CopyActionsFn<H>>,
    /// Children-attribute copy.
    pub(crate) copy_children: Arc<CopyElementsFn<H>>,
    /// Windows-attribute copy.
    pub(crate) copy_windows: Arc<CopyElementsFn<H>>,
    /// Window-server id lookup.
    pub(crate) window_id: Arc<WindowIdFn<H>>,
    /// CF-style element equality for the cycle guard.
    pub(crate) same_element: Arc<SameElementFn<H>>,
    /// Running-application label lookup.
    pub(crate) app_label: Arc<AppLabelFn>,
    /// Running-application bundle URL, framework listing and bundle-id lookup.
    pub(crate) bundle_info: Arc<dyn BundleInfoSource>,
    /// Conditional Chromium accessibility priming.
    pub(crate) prime: Arc<PrimeFn>,
    /// Monitor availability probe.
    pub(crate) monitor: Arc<MonitorFn>,
    /// Readback availability verification.
    pub(crate) readback: Arc<ReadbackFn>,
    /// Monotonic clock seam.
    pub(crate) now: Arc<NowFn>,
    /// Per-node cancellation predicate.
    pub(crate) cancelled: Arc<CancelledFn>,
    /// Publish the captured element list for cached index lookup.
    pub(crate) publish_snapshot: Arc<PublishSnapshotFn<H>>,
}

impl AxSeams<AxElement> {
    /// Build the real macOS seams over [`crate::ffi`].
    #[must_use]
    pub(crate) fn system(
        app_label: Arc<dyn Fn(i32) -> Option<AppLabel> + Send + Sync>,
        bundle_info: Arc<dyn BundleInfoSource>,
    ) -> Self {
        Self {
            create_application: Arc::new(crate::ffi::create_application),
            set_messaging_timeout: Arc::new(crate::ffi::set_messaging_timeout),
            copy_attribute: Arc::new(crate::ffi::copy_attribute_raw),
            copy_attributes: Arc::new(crate::ffi::copy_attributes_raw),
            copy_actions: Arc::new(crate::ffi::copy_action_names_raw),
            copy_children: Arc::new(|element: &AxElement| crate::ffi::copy_children(element).ok()),
            copy_windows: Arc::new(|element: &AxElement| {
                crate::ffi::copy_attribute_elements(element, "AXWindows").ok()
            }),
            window_id: Arc::new(|element: &AxElement| crate::ffi::element_window_id(element).ok()),
            same_element: Arc::new(crate::ffi::elements_equal),
            app_label,
            bundle_info,
            prime: Arc::new(crate::ffi::prime_chromium_ax),
            monitor: Arc::new(crate::ffi::acquire_monitor),
            readback: Arc::new(crate::ffi::readback_capture),
            now: Arc::new(monotonic_now),
            cancelled: Arc::new(|| false),
            publish_snapshot: Arc::new(crate::ffi::publish_snapshot_elements),
        }
    }
}

/// The live accessibility observation provider.
pub(crate) struct LiveObservation<H> {
    seams: AxSeams<H>,
    timeout_bits: AtomicU32,
    bulk_attribute_names: Vec<String>,
    elements: Mutex<HashMap<usize, H>>,
}

/// Lock `elements`, recovering from a poisoned lock.
fn lock_elements<H>(elements: &Mutex<HashMap<usize, H>>) -> MutexGuard<'_, HashMap<usize, H>> {
    elements
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl<H> fmt::Debug for LiveObservation<H> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LiveObservation")
            .finish_non_exhaustive()
    }
}

impl<H> LiveObservation<H> {
    /// Create the delegate from its injected seams.
    #[must_use]
    pub(crate) fn new(seams: AxSeams<H>) -> Self {
        Self {
            seams,
            timeout_bits: AtomicU32::new(DEFAULT_TIMEOUT_SECONDS.to_bits()),
            bulk_attribute_names: BULK_ATTRIBUTE_NAMES
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
            elements: Mutex::new(HashMap::new()),
        }
    }

    fn timeout(&self) -> f32 {
        // Acquire pairs with the Release store in `set_messaging_timeout` so a
        // timeout update is visible before the AX call on the capturing thread.
        f32::from_bits(self.timeout_bits.load(Ordering::Acquire))
    }

    fn timeout_seconds(&self) -> f32 {
        self.timeout()
    }

    fn read_attributes_for(&self, element: &H) -> Result<AttributeMap, FfiError> {
        (self.seams.set_messaging_timeout)(element, self.timeout_seconds())?;
        let reader = SystemAXReader::new(
            |_element: &H, _seconds: f32| {},
            |element: &H, name: &str| (self.seams.copy_attribute)(element, name),
            |element: &H, names: &[String]| (self.seams.copy_attributes)(element, names),
        );
        Ok(reader
            .read(element, &self.bulk_attribute_names)
            .unwrap_or_default())
    }

    fn node_attrs_for(&self, element: &H) -> Result<NodeAttrs, AxError> {
        let attributes = self
            .read_attributes_for(element)
            .map_err(|_error| AxError::MultiAttribute)?;
        let actions = (self.seams.copy_actions)(element).unwrap_or_default();
        Ok(build_node_attrs(&attributes, None, actions))
    }

    fn store_elements(&self, elements: HashMap<usize, H>) {
        let mut guard = lock_elements(&self.elements);
        *guard = elements;
    }
}

impl LiveObservation<AxElement> {
    /// Build the real macOS observation delegate over [`crate::ffi`].
    #[must_use]
    pub(crate) fn system(
        app_label: Arc<dyn Fn(i32) -> Option<AppLabel> + Send + Sync>,
        bundle_info: Arc<dyn BundleInfoSource>,
    ) -> Self {
        Self::new(AxSeams::system(app_label, bundle_info))
    }
}

impl<H> Clock for LiveObservation<H> {
    fn now(&self) -> Duration {
        (self.seams.now)()
    }
}

/// Convert NodeAttrs position/size into snapshot screen bounds.
pub(crate) fn bounds_from_attrs(attrs: &NodeAttrs) -> Option<Bounds> {
    let [x, y] = attrs.position?;
    let [width, height] = attrs.size?;
    Some(Bounds {
        x,
        y,
        width,
        height,
    })
}

impl<H> ObservationProvider for LiveObservation<H>
where
    H: Clone + Send,
{
    fn read_node_attrs(&self, node: &NodeRef) -> Result<NodeAttrs, AxError> {
        let element = {
            let guard = lock_elements(&self.elements);
            guard.get(&node.index()).cloned()
        };
        let Some(element) = element else {
            return Err(AxError::MultiAttribute);
        };
        self.node_attrs_for(&element)
    }

    fn set_messaging_timeout(&self, seconds: f32) {
        // Release publishes the new timeout to threads that Acquire-load it in `timeout`.
        self.timeout_bits
            .store(seconds.to_bits(), Ordering::Release);
    }

    fn classify_app(&self, pid: i32) -> AppClassification {
        let label = (self.seams.app_label)(pid);
        classify_app_pid(pid, label.as_ref(), self.seams.bundle_info.as_ref())
    }

    fn prime_chromium_ax(&self, pid: i32) {
        if !self.classify_app(pid).needs_chromium_prime() {
            return;
        }
        match (self.seams.prime)(pid) {
            Ok(()) => {}
            Err(_error) => {
                // `ObservationProvider::prime_chromium_ax` returns no error, so a
                // failed prime is handled as a best-effort no-op: the app stays
                // unprimed and the following capture reads the standard tree.
            }
        }
    }

    fn acquire_monitor(&self, pid: i32) -> Result<(), PlatformError> {
        (self.seams.monitor)(pid)
    }

    fn capture_snapshot(&self, request: &CaptureRequest) -> Result<AxSnapshot, PlatformError> {
        let app = (self.seams.create_application)(request.pid).map_err(PlatformError::from)?;
        (self.seams.set_messaging_timeout)(&app, self.timeout_seconds())
            .map_err(PlatformError::from)?;
        let window_elements = (self.seams.copy_windows)(&app).unwrap_or_default();
        let label = (self.seams.app_label)(request.pid);
        let classification =
            classify_app_pid(request.pid, label.as_ref(), self.seams.bundle_info.as_ref());
        let app_name = label
            .as_ref()
            .and_then(|label| label.preferred_name().map(str::to_owned))
            .unwrap_or_default();
        let mut window_infos = Vec::new();
        let mut primary_window_id = request.window_id;
        let mut primary_chosen = false;
        let mut selected_window: Option<H> = None;
        for window in window_elements {
            let Some(window_id) = (self.seams.window_id)(&window) else {
                continue;
            };
            let attrs = self.node_attrs_for(&window).unwrap_or_default();
            let is_primary = request
                .window_id
                .map_or(!primary_chosen, |target| target == window_id);
            if is_primary {
                primary_chosen = true;
                primary_window_id = Some(window_id);
            }
            window_infos.push(WindowInfo {
                window_id,
                title: attrs.title.clone().unwrap_or_default(),
                role: if is_primary {
                    WindowRole::Primary
                } else {
                    WindowRole::Other
                },
                frame: bounds_from_attrs(&attrs),
            });
            if request.window_id == Some(window_id) {
                selected_window = Some(window);
            }
        }
        let root = match request.window_id {
            Some(_) => selected_window.ok_or(PlatformError::Unavailable)?,
            None => app,
        };
        let cancelled = || (self.seams.cancelled)();
        let mut budget = TraversalBudget::new(self, super::TraversalMode::Raw, &cancelled);
        let read_attrs = |element: &H| self.node_attrs_for(element);
        let read_children = |element: &H| (self.seams.copy_children)(element).unwrap_or_default();
        let same_element = |left: &H, right: &H| (self.seams.same_element)(left, right);
        let walk = walk_tree(&root, read_attrs, read_children, same_element, &mut budget);
        let super::traverse::TreeWalk {
            nodes,
            elements,
            reasons,
        } = walk;
        let mut element_map = HashMap::with_capacity(nodes.len());
        let mut node_refs = Vec::with_capacity(nodes.len());
        for (node, element) in nodes.iter().zip(elements.iter()) {
            let index = usize::try_from(node.index).unwrap_or(0);
            element_map.insert(index, element.clone());
            node_refs.push(NodeRef::new(index));
        }
        let depths: Vec<usize> = nodes.iter().map(|node| node.depth).collect();
        (self.seams.publish_snapshot)(request.pid, &elements, &depths);
        self.store_elements(element_map);
        let primary = window_infos
            .iter()
            .find(|window| Some(window.window_id) == primary_window_id);
        let captured_bounds = primary.and_then(|window| window.frame);
        let active_surface = ActiveSurfaceMetadata {
            kind: "AXWindow".to_owned(),
            title: primary
                .map(|window| window.title.clone())
                .filter(|title| !title.is_empty()),
            parent_window_id: None,
            is_modal: false,
        };
        let node_count = nodes.len();
        Ok(AxSnapshot {
            pid: request.pid,
            app: app_name,
            root_idx: 0,
            node_count,
            truncated: !reasons.is_empty(),
            truncation_reasons: reasons,
            nodes,
            windows: window_infos,
            primary_window_id,
            ax_host_window_id: None,
            elements: node_refs,
            is_electron: classification.is_electron,
            has_cef: classification.has_cef,
            element_count: node_count,
            active_surface,
            captured_bounds,
            screenshot: None,
        })
    }

    fn readback_capture(&self, pid: i32, window_id: Option<u32>) -> Result<(), PlatformError> {
        (self.seams.readback)(pid, window_id)
    }
}

#[cfg(test)]
mod tests;
