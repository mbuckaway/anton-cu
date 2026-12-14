// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `list_apps` implementation over AppKit and the file system.
//!
//! The crate scans the three application roots for `.app` bundles and merges
//! the `NSWorkspace` running apps on top. A running app wins on its bundle id,
//! and the result is sorted by localized case-insensitive name, then bundle id
//! (`source-inventory.md:198`; `tool-schemas.json` `list_apps`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cu_core::platform::{AppEntry, AppLister, PlatformError};
use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
use objc2_foundation::{NSBundle, NSString};

/// The system application roots.
const SYSTEM_ROOTS: [&str; 2] = ["/Applications", "/System/Applications"];

/// The `Info.plist` keys that carry a display name, in preference order.
const NAME_KEYS: [&str; 2] = ["CFBundleDisplayName", "CFBundleName"];

/// The `list_apps` implementation for the current user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacApps {
    home: PathBuf,
}

impl MacApps {
    /// Create the lister for `home`.
    #[must_use]
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self { home: home.into() }
    }

    /// Return the home directory whose `Applications` folder is scanned.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }
}

impl AppLister for MacApps {
    fn list_apps(&self, running_only: bool) -> Result<Vec<AppEntry>, PlatformError> {
        let running = running_apps();
        if running_only {
            return Ok(merge_apps(Vec::new(), running));
        }
        Ok(merge_apps(installed_apps(&self.home), running))
    }
}

/// Merge installed and running apps and sort the result.
///
/// A running entry replaces an installed entry with the same bundle id. An
/// entry with an empty name or bundle id is dropped.
#[must_use]
pub fn merge_apps(installed: Vec<AppEntry>, running: Vec<AppEntry>) -> Vec<AppEntry> {
    let mut merged: BTreeMap<String, AppEntry> = BTreeMap::new();
    for entry in installed {
        if !entry.bundle_id.is_empty() {
            merged.insert(entry.bundle_id.clone(), entry);
        }
    }
    for entry in running {
        if !entry.bundle_id.is_empty() {
            merged.insert(entry.bundle_id.clone(), entry);
        }
    }
    let mut entries: Vec<AppEntry> = merged
        .into_values()
        .filter(|entry| !entry.name.is_empty())
        .collect();
    entries.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.bundle_id.cmp(&right.bundle_id))
    });
    entries
}

/// Return the three application roots, with the user root under `home`.
#[must_use]
pub fn scan_roots(home: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = SYSTEM_ROOTS.iter().map(PathBuf::from).collect();
    roots.push(home.join("Applications"));
    roots
}

/// Return true when `path` names an `.app` directory.
#[must_use]
pub fn is_app_bundle(path: &Path) -> bool {
    path.extension().and_then(|extension| extension.to_str()) == Some("app")
}

/// Scan the three application roots under `home`.
fn installed_apps(home: &Path) -> Vec<AppEntry> {
    installed_apps_in(&scan_roots(home))
}

/// Scan `roots` for installed application bundles.
fn installed_apps_in(roots: &[PathBuf]) -> Vec<AppEntry> {
    let mut entries = Vec::new();
    for root in roots {
        let Ok(children) = std::fs::read_dir(root) else {
            continue;
        };
        for child in children.flatten() {
            let path = child.path();
            if !is_app_bundle(&path) {
                continue;
            }
            if let Some(entry) = bundle_entry(&path) {
                entries.push(entry);
            }
        }
    }
    entries
}

/// Read one bundle's identifier and name, or return `None`.
fn bundle_entry(path: &Path) -> Option<AppEntry> {
    let text = path.to_str()?;
    let bundle = NSBundle::bundleWithPath(&NSString::from_str(text))?;
    let bundle_id = bundle.bundleIdentifier()?.to_string();
    let name = NAME_KEYS
        .iter()
        .find_map(|key| info_string(&bundle, key))
        .or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_owned)
        })?;
    if bundle_id.is_empty() || name.is_empty() {
        return None;
    }
    Some(AppEntry::new(name, bundle_id, 0))
}

/// Read one `Info.plist` string value.
fn info_string(bundle: &NSBundle, key: &str) -> Option<String> {
    let value = bundle.objectForInfoDictionaryKey(&NSString::from_str(key))?;
    let text = value.downcast::<NSString>().ok()?;
    Some(text.to_string())
}

/// Return the running apps that a tool can target.
fn running_apps() -> Vec<AppEntry> {
    let workspace = NSWorkspace::sharedWorkspace();
    let apps = workspace.runningApplications();
    apps.iter()
        .filter(|app| {
            is_targetable(
                app.isTerminated(),
                app.activationPolicy() == NSApplicationActivationPolicy::Prohibited,
            )
        })
        .filter_map(|app| {
            let bundle_id = app.bundleIdentifier().map(|value| value.to_string());
            let name = app.localizedName().map(|value| value.to_string());
            running_entry(
                bundle_id.as_deref(),
                name.as_deref(),
                app.processIdentifier(),
            )
        })
        .collect()
}

/// Return true when the running app is alive and not a background-only service.
fn is_targetable(terminated: bool, prohibited: bool) -> bool {
    !terminated && !prohibited
}

/// Build an entry for one running application.
///
/// Return `None` for an absent or empty bundle id. An absent or empty name
/// falls back to the bundle id.
fn running_entry(bundle_id: Option<&str>, name: Option<&str>, pid: i32) -> Option<AppEntry> {
    let bundle_id = bundle_id?;
    if bundle_id.is_empty() {
        return None;
    }
    let name = name.filter(|name| !name.is_empty()).unwrap_or(bundle_id);
    Some(AppEntry::new(name, bundle_id, pid))
}

#[cfg(test)]
mod tests;
