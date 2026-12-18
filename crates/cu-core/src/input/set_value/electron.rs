// SPDX-License-Identifier: LicenseRef-Proprietary

//! The Electron `set_value` order and route predicate (RE4 RT41).
//!
//! The staged-vs-legacy order is data, not a second code path. The 0.7.10
//! `shouldRouteSetValueThroughElectronTextPath` body is not decompiled
//! (U-31, Gap 43), so the target rule is recorded as an OPEN approximation.

/// The backend label for the staged background replacement path (U-31).
pub const USED_BACKEND_BACKGROUND_MENU_PASTE: &str = "background_menu_paste";

/// The target environment key that selects the legacy `AXValue`-first path.
pub const AXWRITE_FIRST_ENV: &str = "ANTON_CU_SET_VALUE_AXWRITE_FIRST";

/// The 0.7.10 provenance environment key; the target never reads it.
pub const AXWRITE_FIRST_PROVENANCE_ENV: &str = "KIMI_CU_SET_VALUE_AXWRITE_FIRST";

/// Name one ordered step of the Electron text path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElectronStep {
    /// Clear the existing field content before replacement.
    Clear,
    /// Type the replacement in the background.
    Type,
    /// Focus the target with a click before the AX value write.
    FocusClick,
    /// Write the value directly through `AXValue`.
    AxValueWrite,
}

/// The default staged background replacement order.
pub const STAGED_ORDER: [ElectronStep; 2] = [ElectronStep::Clear, ElectronStep::Type];

/// The legacy order selected by `ANTON_CU_SET_VALUE_AXWRITE_FIRST=0`.
pub const LEGACY_ORDER: [ElectronStep; 2] = [ElectronStep::FocusClick, ElectronStep::AxValueWrite];

/// Return the ordered steps for the Electron path.
#[must_use]
pub fn order(legacy_axwrite_first: bool) -> &'static [ElectronStep] {
    if legacy_axwrite_first {
        &LEGACY_ORDER
    } else {
        &STAGED_ORDER
    }
}

/// Return true when the environment value selects the legacy path.
///
/// Only the exact value `"0"` selects the legacy path.
#[must_use]
pub fn legacy_axwrite_first(env_value: Option<&str>) -> bool {
    env_value == Some("0")
}

/// Return true when an Electron target routes through the Electron text path.
///
/// The 0.7.10 helper body is not decompiled (U-31, Gap 43); the target rule
/// routes an Electron target whose role is a CEF text role or unknown.
#[must_use]
pub fn should_route_through_electron_text_path(
    is_electron_app: bool,
    _has_cef_app: bool,
    role: Option<&str>,
    _has_snapshot: bool,
    _index: i64,
) -> bool {
    is_electron_app && role.is_none_or(crate::input::set_value::is_cef_text_role)
}
