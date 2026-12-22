// SPDX-License-Identifier: LicenseRef-Proprietary

//! The pure update check: release version, deterministic asset URLs, the
//! signed `SHA256SUMS` trust chain and the offline fixture source/fetcher.
//!
//! No HTTP client lives here. `cu-service` implements [`ReleaseSource`] and
//! [`ReleaseFetcher`] over GitHub Releases.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use super::UpdateError;
use super::verify::{verify_minisign, verify_sha256_bytes};

/// The GitHub Releases latest-release API URL (tag read only).
pub const RELEASES_LATEST_URL: &str =
    "https://api.github.com/repos/mbuckaway/anton-cu/releases/latest";

/// The deterministic GitHub Releases download base URL.
pub const DOWNLOADS_BASE_URL: &str = "https://github.com/mbuckaway/anton-cu/releases/download";

/// The signed checksum list asset name.
pub const CHECKSUMS_NAME: &str = "SHA256SUMS";

/// The minisign signature asset name.
pub const SIGNATURE_NAME: &str = "SHA256SUMS.minisig";

/// The suffix of the macOS arm64 disk image asset.
pub const ASSET_SUFFIX: &str = "-arm64.dmg";

/// The fixture release metadata file name.
pub const FIXTURE_RELEASE_FILE: &str = "release.json";

/// One verified release candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// The release version without the leading `v`.
    pub version: String,
    /// The deterministic DMG asset URL.
    pub asset_url: String,
    /// The per-asset SHA-256 read from the verified `SHA256SUMS`.
    pub sha256: String,
    /// The deterministic `SHA256SUMS.minisig` URL.
    pub signature_url: String,
}

/// Read the latest release version without fetching its assets.
pub trait ReleaseSource {
    /// Return the latest version when it is newer than `current`, else `None`.
    ///
    /// # Errors
    ///
    /// Return [`UpdateError::DownloadFailed`] when the release cannot be read.
    fn latest_version(&self, current: &str) -> Result<Option<String>, UpdateError>;
}

/// Fetch release asset bytes by URL.
pub trait ReleaseFetcher {
    /// Fetch one URL and return its bytes.
    ///
    /// # Errors
    ///
    /// Return [`UpdateError::DownloadFailed`] when the transfer fails.
    fn fetch(&self, url: &str) -> Result<Vec<u8>, UpdateError>;
}

/// Return the deterministic asset file name for `version`.
#[must_use]
pub fn asset_name(version: &str) -> String {
    format!("anton-cu-{version}{ASSET_SUFFIX}")
}

/// Return the deterministic DMG asset URL for `version`.
#[must_use]
pub fn asset_url(version: &str) -> String {
    format!("{DOWNLOADS_BASE_URL}/v{version}/{}", asset_name(version))
}

/// Return the deterministic `SHA256SUMS.minisig` URL for `version`.
#[must_use]
pub fn signature_url(version: &str) -> String {
    format!("{DOWNLOADS_BASE_URL}/v{version}/{SIGNATURE_NAME}")
}

/// Return the deterministic `SHA256SUMS` URL for `version`.
#[must_use]
pub fn checksum_url(version: &str) -> String {
    format!("{DOWNLOADS_BASE_URL}/v{version}/{CHECKSUMS_NAME}")
}

/// Derive the `SHA256SUMS` URL from a `SHA256SUMS.minisig` URL.
///
/// # Errors
///
/// Return [`UpdateError::SignatureMismatch`] when the URL does not end in
/// `.minisig`.
pub fn checksum_url_from_signature(signature_url: &str) -> Result<&str, UpdateError> {
    signature_url
        .strip_suffix(".minisig")
        .ok_or(UpdateError::SignatureMismatch)
}

/// Parse a three-part numeric version with an optional leading `v`.
#[must_use]
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let trimmed = text.trim();
    let body = match trimmed.strip_prefix('v') {
        Some(rest) => rest,
        None => trimmed,
    };
    let mut parts = body.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Return whether `candidate` is newer than `current`.
///
/// # Errors
///
/// Return [`UpdateError::DownloadFailed`] when either version is malformed.
pub fn version_is_newer(candidate: &str, current: &str) -> Result<bool, UpdateError> {
    let candidate = parse_version(candidate).ok_or(UpdateError::DownloadFailed)?;
    let current = parse_version(current).ok_or(UpdateError::DownloadFailed)?;
    Ok(candidate > current)
}

/// Return the file name segment of a release asset URL.
///
/// # Errors
///
/// Return [`UpdateError::DownloadFailed`] for an empty name or a path
/// traversal segment.
pub fn url_file_name(url: &str) -> Result<&str, UpdateError> {
    let name = url.rsplit('/').next().ok_or(UpdateError::DownloadFailed)?;
    if name.is_empty() || name == "." || name == ".." || name.contains('?') || name.contains('#') {
        return Err(UpdateError::DownloadFailed);
    }
    Ok(name)
}

/// Read the per-asset digest from a `SHA256SUMS` text.
///
/// The line format is `<64 hex digits>  <file name>`. A malformed line is
/// skipped; an absent asset line returns `None`.
#[must_use]
pub fn parse_checksum_line(sums: &str, asset_name: &str) -> Option<String> {
    for line in sums.lines() {
        let mut fields = line.split_whitespace();
        let Some(digest) = fields.next() else {
            continue;
        };
        let Some(name) = fields.next() else {
            continue;
        };
        if name == asset_name
            && digest.len() == 64
            && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Some(digest.to_owned());
        }
    }
    None
}

/// Fetch `SHA256SUMS`, verify its minisign signature first and return its
/// UTF-8 text.
///
/// # Errors
///
/// Return a fetch, signature or UTF-8 typed error.
pub fn verified_checksums(
    fetcher: &dyn ReleaseFetcher,
    signature_url: &str,
    public_key: &[u8],
) -> Result<String, UpdateError> {
    let sums_url = checksum_url_from_signature(signature_url)?;
    let signature = fetcher.fetch(signature_url)?;
    let sums = fetcher.fetch(sums_url)?;
    verify_minisign(&sums, &signature, public_key)?;
    String::from_utf8(sums).map_err(|_| UpdateError::ChecksumMismatch)
}

/// Run the user-initiated trust chain for `current_version`.
///
/// The latest tag is read first; the minisign signature over `SHA256SUMS` is
/// verified before the per-asset digest is read.
///
/// # Errors
///
/// Return a download, signature or checksum typed error.
pub fn check_for_update(
    source: &dyn ReleaseSource,
    fetcher: &dyn ReleaseFetcher,
    current_version: &str,
    public_key: &[u8],
) -> Result<Option<ReleaseInfo>, UpdateError> {
    let Some(version) = source.latest_version(current_version)? else {
        return Ok(None);
    };
    let sig_url = signature_url(&version);
    let sums = verified_checksums(fetcher, &sig_url, public_key)?;
    let digest =
        parse_checksum_line(&sums, &asset_name(&version)).ok_or(UpdateError::ChecksumMismatch)?;
    Ok(Some(ReleaseInfo {
        asset_url: asset_url(&version),
        version,
        sha256: digest,
        signature_url: sig_url,
    }))
}

/// Re-verify the trust chain, check the argued digest, fetch the asset and
/// verify its SHA-256.
///
/// Any mismatch aborts typed before the caller creates a staging or state
/// directory.
///
/// # Errors
///
/// Return [`UpdateError::SignatureMismatch`] when the signature fails,
/// [`UpdateError::ChecksumMismatch`] when the argued or asset digest differs,
/// and [`UpdateError::DownloadFailed`] for a fetch or URL failure.
pub fn download_verified_asset(
    fetcher: &dyn ReleaseFetcher,
    signature_url: &str,
    asset_url: &str,
    expected_sha256: &str,
    public_key: &[u8],
) -> Result<Vec<u8>, UpdateError> {
    let sums = verified_checksums(fetcher, signature_url, public_key)?;
    let name = url_file_name(asset_url)?;
    let digest = parse_checksum_line(&sums, name).ok_or(UpdateError::ChecksumMismatch)?;
    if !digest.eq_ignore_ascii_case(expected_sha256.trim()) {
        return Err(UpdateError::ChecksumMismatch);
    }
    let asset = fetcher.fetch(asset_url)?;
    verify_sha256_bytes(&asset, &digest)?;
    Ok(asset)
}

/// An offline release source backed by a fixture tree's `release.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureSource {
    root: PathBuf,
}

impl FixtureSource {
    /// Build a fixture source rooted at `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl ReleaseSource for FixtureSource {
    fn latest_version(&self, current: &str) -> Result<Option<String>, UpdateError> {
        let bytes = fs::read(self.root.join(FIXTURE_RELEASE_FILE))
            .map_err(|_| UpdateError::DownloadFailed)?;
        let value: Value =
            serde_json::from_slice(&bytes).map_err(|_| UpdateError::DownloadFailed)?;
        let tag = value
            .get("tag_name")
            .and_then(Value::as_str)
            .ok_or(UpdateError::DownloadFailed)?;
        let version = match tag.strip_prefix('v') {
            Some(rest) => rest,
            None => tag,
        };
        if version_is_newer(version, current)? {
            Ok(Some(version.to_owned()))
        } else {
            Ok(None)
        }
    }
}

/// An offline fetcher backed by a fixture tree's asset files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureFetcher {
    root: PathBuf,
}

impl FixtureFetcher {
    /// Build a fixture fetcher rooted at `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl ReleaseFetcher for FixtureFetcher {
    fn fetch(&self, url: &str) -> Result<Vec<u8>, UpdateError> {
        let name = url_file_name(url)?;
        fs::read(self.root.join(name)).map_err(|_| UpdateError::DownloadFailed)
    }
}
