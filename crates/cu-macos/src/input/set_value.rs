// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `set_value` host over the existing AX reader and pid-scoped input
//! layer (RE4 RT41).
//!
//! The element cache, element resolution, native-sheet predicate, pending
//! editor-write table, focus click, window visibility, `AXValue` setter and
//! staged Electron mechanics are not decompiled (Gap 43), so those seams
//! degrade to a typed refusal or a no-op instead of inventing a delivery path.
//! No global post, low-level HID call or cursor warp exists here.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use cu_core::input::set_value::{
    ElementHandle, FocusClickRequest, SetValueHost, decode_type_text_args, encode_type_text_args,
};
use cu_core::platform::{AppClassification, AppLabel, PlatformError};
use cu_core::result::OkResult;
use cu_core::tools::type_text::Args as TypeTextArgs;
use objc2_app_kit::NSWorkspace;

use super::type_text::renderer_from_label;

type CachedFn = dyn Fn(i32, i64) -> Option<ElementHandle> + Send + Sync;
type ResolveFn = dyn Fn(i32, i64) -> Option<ElementHandle> + Send + Sync;
type NativeSheetFn = dyn Fn(ElementHandle) -> Option<bool> + Send + Sync;
type RoleFn = dyn Fn(i32, ElementHandle) -> Option<String> + Send + Sync;
type ClassifyFn = dyn Fn(i32) -> AppClassification + Send + Sync;
type PendingFn = dyn Fn(i32, Option<u32>, u8) -> Option<OkResult> + Send + Sync;
type RecordFn = dyn Fn(i32, i64, u8) + Send + Sync;
type AxSetFn = dyn Fn(i32, ElementHandle, &str) -> Result<(), PlatformError> + Send + Sync;
type AxReadFn = dyn Fn(i32, ElementHandle) -> Option<String> + Send + Sync;
type FocusClickFn = dyn Fn(&FocusClickRequest) + Send + Sync;
type VisibleFn = dyn Fn(i32) -> Option<f64> + Send + Sync;
type RendererFn = dyn Fn(i32) -> bool + Send + Sync;
type EncodeFn = dyn Fn(&TypeTextArgs) -> Option<String> + Send + Sync;
type DispatchFn = dyn Fn(i32, &str) -> OkResult + Send + Sync;
type ClearFn = dyn Fn(i32, ElementHandle) -> Result<(), PlatformError> + Send + Sync;
type TypeFn = dyn Fn(i32, ElementHandle, &str) -> Result<(), PlatformError> + Send + Sync;
type SleepFn = dyn Fn(Duration) + Send + Sync;
type EnvFn = dyn Fn(&str) -> Option<String> + Send + Sync;

/// Hold the injected callbacks that back [`MacSetValueHost`].
#[derive(Clone)]
pub(crate) struct SetValueSeams {
    pub(crate) cached_element: Arc<CachedFn>,
    pub(crate) resolve_element: Arc<ResolveFn>,
    pub(crate) is_native_sheet: Arc<NativeSheetFn>,
    pub(crate) element_role: Arc<RoleFn>,
    pub(crate) classify_app: Arc<ClassifyFn>,
    pub(crate) pending_guard: Arc<PendingFn>,
    pub(crate) record_action: Arc<RecordFn>,
    pub(crate) ax_set_value: Arc<AxSetFn>,
    pub(crate) ax_string_value: Arc<AxReadFn>,
    pub(crate) focus_click: Arc<FocusClickFn>,
    pub(crate) visible_fraction: Arc<VisibleFn>,
    pub(crate) renderer: Arc<RendererFn>,
    pub(crate) encode_type_text: Arc<EncodeFn>,
    pub(crate) dispatch_type_text: Arc<DispatchFn>,
    pub(crate) electron_clear: Arc<ClearFn>,
    pub(crate) electron_type: Arc<TypeFn>,
    pub(crate) sleep: Arc<SleepFn>,
    pub(crate) env: Arc<EnvFn>,
}

/// The macOS host that implements the core `set_value` seam.
#[derive(Clone)]
pub struct MacSetValueHost {
    seams: SetValueSeams,
}

impl fmt::Debug for MacSetValueHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacSetValueHost")
            .finish_non_exhaustive()
    }
}

impl MacSetValueHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: SetValueSeams) -> Self {
        Self { seams }
    }
}

impl SetValueHost for MacSetValueHost {
    fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle> {
        (self.seams.cached_element)(pid, index)
    }

    fn resolve_element(&self, pid: i32, index: i64) -> Option<ElementHandle> {
        (self.seams.resolve_element)(pid, index)
    }

    fn is_independent_native_sheet_text_field(&self, element: ElementHandle) -> Option<bool> {
        (self.seams.is_native_sheet)(element)
    }

    fn element_role(&self, pid: i32, element: ElementHandle) -> Option<String> {
        (self.seams.element_role)(pid, element)
    }

    fn classify_app(&self, pid: i32) -> AppClassification {
        (self.seams.classify_app)(pid)
    }

    fn pending_editor_write_guard(
        &self,
        pid: i32,
        window_id: Option<u32>,
        operation: u8,
    ) -> Option<OkResult> {
        (self.seams.pending_guard)(pid, window_id, operation)
    }

    fn record_action(&self, pid: i32, index: i64, kind: u8) {
        (self.seams.record_action)(pid, index, kind);
    }

    fn ax_set_value(
        &self,
        pid: i32,
        element: ElementHandle,
        value: &str,
    ) -> Result<(), PlatformError> {
        (self.seams.ax_set_value)(pid, element, value)
    }

    fn ax_string_value(&self, pid: i32, element: ElementHandle) -> Option<String> {
        (self.seams.ax_string_value)(pid, element)
    }

    fn focus_click_for_set_value(&self, request: &FocusClickRequest) {
        (self.seams.focus_click)(request);
    }

    fn resolve_window_visible_fraction(&self, pid: i32) -> Option<f64> {
        (self.seams.visible_fraction)(pid)
    }

    fn renderer_editing_family(&self, pid: i32) -> bool {
        (self.seams.renderer)(pid)
    }

    fn encode_type_text_args(&self, args: &TypeTextArgs) -> Option<String> {
        (self.seams.encode_type_text)(args)
    }

    fn dispatch_type_text(&self, pid: i32, payload: &str) -> OkResult {
        (self.seams.dispatch_type_text)(pid, payload)
    }

    fn electron_clear(&self, pid: i32, element: ElementHandle) -> Result<(), PlatformError> {
        (self.seams.electron_clear)(pid, element)
    }

    fn electron_type(
        &self,
        pid: i32,
        element: ElementHandle,
        value: &str,
    ) -> Result<(), PlatformError> {
        (self.seams.electron_type)(pid, element, value)
    }

    fn sleep(&self, duration: Duration) {
        (self.seams.sleep)(duration);
    }

    fn axwrite_first_env(&self, key: &str) -> Option<String> {
        (self.seams.env)(key)
    }
}

fn unavailable_result() -> OkResult {
    cu_core::error::ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn system_seams() -> SetValueSeams {
    SetValueSeams {
        cached_element: Arc::new(|_pid, _index| None),
        resolve_element: Arc::new(|_pid, _index| None),
        is_native_sheet: Arc::new(|_element| None),
        element_role: Arc::new(|_pid, _element| None),
        classify_app: Arc::new(classify_app_pid),
        pending_guard: Arc::new(|_pid, _window_id, _operation| Some(unavailable_result())),
        record_action: Arc::new(|_pid, _index, _kind| {}),
        ax_set_value: Arc::new(|_pid, _element, _value| Err(PlatformError::Unavailable)),
        ax_string_value: Arc::new(|_pid, _element| None),
        focus_click: Arc::new(|_request| {}),
        visible_fraction: Arc::new(|_pid| None),
        renderer: Arc::new(renderer_for_pid),
        encode_type_text: Arc::new(encode_type_text_args),
        dispatch_type_text: Arc::new(dispatch_type_text_payload),
        electron_clear: Arc::new(|_pid, _element| Err(PlatformError::Unavailable)),
        electron_type: Arc::new(|_pid, _element, _value| Err(PlatformError::Unavailable)),
        sleep: Arc::new(std::thread::sleep),
        env: Arc::new(cu_core::config::env_value),
    }
}

fn system_app_label(pid: i32) -> Option<AppLabel> {
    let workspace = NSWorkspace::sharedWorkspace();
    let applications = workspace.runningApplications();
    applications
        .iter()
        .find(|application| application.processIdentifier() == pid)
        .map(|application| AppLabel {
            bundle_id: application
                .bundleIdentifier()
                .map(|value| value.to_string()),
            name: application.localizedName().map(|value| value.to_string()),
        })
}

/// Classify one application label for `set_value` routing.
#[must_use]
pub(crate) fn classify_set_value_app(label: Option<&AppLabel>) -> AppClassification {
    crate::ax::chromium::classify_app_label(label)
}

fn classify_app_pid(pid: i32) -> AppClassification {
    classify_set_value_app(system_app_label(pid).as_ref())
}

fn renderer_for_pid(pid: i32) -> bool {
    renderer_from_label(system_app_label(pid).as_ref())
}

/// Refuse a valid re-dispatch payload with the typed unavailable failure.
#[must_use]
pub(crate) fn dispatch_type_text_payload(_pid: i32, payload: &str) -> OkResult {
    if decode_type_text_args(payload).is_none() {
        return cu_core::error::ToolFailure::BadArgs.into_result();
    }
    cu_core::error::ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

#[cfg(test)]
mod tests;
