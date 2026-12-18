// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `type_text` host over the existing AX reader and pid-scoped
//! input layer (RE4 RT38).
//!
//! Readback uses `crate::ffi`'s AX attribute reads and the existing `ax`
//! attribute types. The base keyboard delivery body and the AX string write
//! are not decompiled (Gap 43), so those seams degrade to a typed refusal
//! instead of inventing a delivery path. No global post, low-level HID call or
//! cursor warp exists here.

use std::sync::Arc;
use std::time::Duration;

use cu_core::input::type_text::{
    AxRedelivery, AxRedeliveryRequest, FieldSnapshot, SubmitOutcome, TypeTextHost, TypeTextTarget,
    WriteInput, WriteOutcome,
};
use cu_core::platform::{AppLabel, EventBoundary, InputEvent, PlatformError};
use objc2_app_kit::NSWorkspace;

use super::post::MacInput;
use crate::ax::attrs::RawValue;
use crate::ax::chromium::classify_app_label;
use crate::ffi::{AxElement, create_application, set_messaging_timeout};

/// The macOS virtual key code for Return.
const RETURN_KEY_CODE: u16 = 36;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

/// The AX attribute that names the focused element.
const FOCUSED_ELEMENT_ATTRIBUTE: &str = "AXFocusedUIElement";

/// The AX attributes read for the target field.
const ROLE_ATTRIBUTE: &str = "AXRole";
const VALUE_ATTRIBUTE: &str = "AXValue";
const PLACEHOLDER_ATTRIBUTE: &str = "AXPlaceholderValue";

type FrontmostFn = dyn Fn() -> Option<i32> + Send + Sync;
type ReadFn = dyn Fn(i32, &TypeTextTarget) -> FieldSnapshot + Send + Sync;
type WriteFn = dyn Fn(i32, &WriteInput) -> Result<WriteOutcome, PlatformError> + Send + Sync;
type RedeliverFn = dyn Fn(i32, &AxRedeliveryRequest) -> AxRedelivery + Send + Sync;
type RendererFn = dyn Fn(i32) -> bool + Send + Sync;
type SubmitFn = dyn Fn(i32) -> SubmitOutcome + Send + Sync;
type SleepFn = dyn Fn(Duration) + Send + Sync;

/// Hold the injected callbacks that back [`MacTypeTextHost`].
#[derive(Clone)]
pub(crate) struct TypeTextSeams {
    pub(crate) frontmost: Arc<FrontmostFn>,
    pub(crate) read_field: Arc<ReadFn>,
    pub(crate) write_text: Arc<WriteFn>,
    pub(crate) ax_redeliver: Arc<RedeliverFn>,
    pub(crate) renderer: Arc<RendererFn>,
    pub(crate) submit: Arc<SubmitFn>,
    pub(crate) sleep: Arc<SleepFn>,
}

/// The macOS host that implements the core `type_text` seam.
#[derive(Clone)]
pub struct MacTypeTextHost {
    seams: TypeTextSeams,
}

impl std::fmt::Debug for MacTypeTextHost {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MacTypeTextHost")
            .finish_non_exhaustive()
    }
}

impl MacTypeTextHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: TypeTextSeams) -> Self {
        Self { seams }
    }
}

impl TypeTextHost for MacTypeTextHost {
    fn frontmost_pid(&self) -> Option<i32> {
        (self.seams.frontmost)()
    }

    fn read_field(&self, pid: i32, target: &TypeTextTarget) -> FieldSnapshot {
        (self.seams.read_field)(pid, target)
    }

    fn write_text(&self, pid: i32, input: &WriteInput) -> Result<WriteOutcome, PlatformError> {
        (self.seams.write_text)(pid, input)
    }

    fn ax_redeliver(&self, pid: i32, input: &AxRedeliveryRequest) -> AxRedelivery {
        (self.seams.ax_redeliver)(pid, input)
    }

    fn renderer_editing_family(&self, pid: i32) -> bool {
        (self.seams.renderer)(pid)
    }

    fn submit(&self, pid: i32) -> SubmitOutcome {
        (self.seams.submit)(pid)
    }

    fn sleep(&self, duration: Duration) {
        (self.seams.sleep)(duration);
    }
}

fn system_seams() -> TypeTextSeams {
    TypeTextSeams {
        frontmost: Arc::new(system_frontmost_pid),
        read_field: Arc::new(system_read_field),
        write_text: Arc::new(system_write_text),
        ax_redeliver: Arc::new(system_redeliver),
        renderer: Arc::new(system_renderer),
        submit: Arc::new(system_submit),
        sleep: Arc::new(std::thread::sleep),
    }
}

fn system_frontmost_pid() -> Option<i32> {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|application| application.processIdentifier())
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

fn system_renderer(pid: i32) -> bool {
    let label = system_app_label(pid);
    renderer_from_label(label.as_ref())
}

/// Return true when the app label names a renderer editing family.
#[must_use]
pub(crate) fn renderer_from_label(label: Option<&AppLabel>) -> bool {
    let classification = classify_app_label(label);
    classification.is_electron
        || classification.has_cef
        || classification.has_chromium_input_surface
}

/// Return the focused element of `pid`, when the AX read succeeds.
fn focused_element(pid: i32) -> Option<AxElement> {
    let app = create_application(pid).ok()?;
    set_messaging_timeout(&app, AX_TIMEOUT_SECONDS).ok()?;
    crate::ffi::copy_attribute_elements(&app, FOCUSED_ELEMENT_ATTRIBUTE)
        .ok()?
        .into_iter()
        .next()
}

fn system_read_field(pid: i32, _target: &TypeTextTarget) -> FieldSnapshot {
    let Some(element) = focused_element(pid) else {
        return FieldSnapshot::default();
    };
    let role = string_from_raw(crate::ffi::copy_attribute_raw(&element, ROLE_ATTRIBUTE).1);
    let value = string_from_raw(crate::ffi::copy_attribute_raw(&element, VALUE_ATTRIBUTE).1);
    let placeholder =
        string_from_raw(crate::ffi::copy_attribute_raw(&element, PLACEHOLDER_ATTRIBUTE).1);
    FieldSnapshot {
        value,
        selection: None,
        role,
        placeholder,
    }
}

/// Map one raw AX attribute value to a string.
#[must_use]
pub(crate) fn string_from_raw(value: Option<RawValue>) -> Option<String> {
    match value {
        Some(RawValue::String(text)) => Some(text),
        Some(_) | None => None,
    }
}

fn system_write_text(_pid: i32, _input: &WriteInput) -> Result<WriteOutcome, PlatformError> {
    // The base typeText delivery body is not decompiled (Gap 43); the seam
    // refuses typed rather than inventing a delivery path.
    Err(PlatformError::Unavailable)
}

/// Return the AX redelivery outcome when no safe AX string write exists.
#[must_use]
pub(crate) fn redelivery_with_focus(has_focus: bool) -> AxRedelivery {
    if has_focus {
        AxRedelivery::DidNotVerify
    } else {
        AxRedelivery::LiveEditorMissing
    }
}

fn system_redeliver(pid: i32, _input: &AxRedeliveryRequest) -> AxRedelivery {
    redelivery_with_focus(focused_element(pid).is_some())
}

/// Return the submit outcome from the focus check and the Return delivery.
#[must_use]
pub(crate) fn submit_outcome_with(
    focused: impl FnOnce() -> bool,
    deliver: impl FnOnce() -> Result<(), PlatformError>,
) -> SubmitOutcome {
    if !focused() {
        return SubmitOutcome::LiveEditorMissing;
    }
    match deliver() {
        Ok(()) => SubmitOutcome::Delivered,
        Err(error) => SubmitOutcome::DeliveryFailed(error),
    }
}

fn system_submit(pid: i32) -> SubmitOutcome {
    submit_outcome_with(
        || focused_element(pid).is_some(),
        || {
            let input = MacInput::new();
            input.post_to_pid(
                pid,
                &InputEvent::Key {
                    code: RETURN_KEY_CODE,
                },
            )
        },
    )
}

#[cfg(test)]
mod tests;
