// SPDX-License-Identifier: LicenseRef-Proprietary

//! Shared verification outcomes and the no-auto-repeat contract (RE4 RT37).
//!
//! A delivered action whose postcondition is not positively observed reports
//! `ok:true`, `verified:false`, `effect:"unverifiable"` and the follow-up
//! verification channel. The port never repeats the action automatically; the
//! caller re-observes before any retry (`docs/DESIGN.md` §7.1).

use crate::result::OkResult;

/// The effect marker for a delivered action whose effect was not observed.
pub const EFFECT_UNVERIFIABLE: &str = "unverifiable";

/// The follow-up verification channel for an unobserved effect.
pub const VERIFICATION_SCREENSHOT: &str = "screenshot";

/// Return the shared unverifiable outcome.
///
/// The result is `ok:true`, `verified:false`, `effect:"unverifiable"` and
/// `verification_required:"screenshot"`; every other optional field is nil.
#[must_use]
pub fn unverifiable() -> OkResult {
    OkResult {
        error_code: None,
        recovery: None,
        ax_error: None,
        ok: true,
        error: None,
        editor_write_diagnosis: None,
        selected_text: None,
        occluded: None,
        verified: Some(false),
        verification_required: Some(VERIFICATION_SCREENSHOT.to_owned()),
        effect: Some(EFFECT_UNVERIFIABLE.to_owned()),
        message: None,
        used_backend: None,
        foreground_changed: None,
        user_intervened: None,
        window_id: None,
        window_ready: None,
        reused_existing: None,
    }
}

/// Normalize a delivered action result whose postcondition was not observed.
///
/// An ok result with `verified == false` and no qualitative effect takes the
/// shared unverifiable effect marker. The function never repeats the action.
#[must_use]
pub fn normalize_delivery(mut result: OkResult) -> OkResult {
    if result.ok && result.verified == Some(false) && result.effect.is_none() {
        result.effect = Some(EFFECT_UNVERIFIABLE.to_owned());
        if result.verification_required.is_none() {
            result.verification_required = Some(VERIFICATION_SCREENSHOT.to_owned());
        }
    }
    result
}

/// Return true when the result reports an unobserved effect.
#[must_use]
pub fn is_unverifiable(result: &OkResult) -> bool {
    result.verified == Some(false) || result.effect.as_deref() == Some(EFFECT_UNVERIFIABLE)
}

/// Return whether the service may automatically repeat a delivered action.
///
/// The service never retries a tool on the caller's behalf; an unverifiable
/// result requires re-observation first.
#[must_use]
pub const fn should_retry(_result: &OkResult) -> bool {
    false
}

#[cfg(test)]
mod tests;
