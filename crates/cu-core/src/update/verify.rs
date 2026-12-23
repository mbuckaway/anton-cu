// SPDX-License-Identifier: LicenseRef-Proprietary

//! Checksum and minisign verification for updates.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};

use super::UpdateError;

/// Return the lowercase hex SHA-256 of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len().saturating_mul(2));
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Verify `data` against a hex SHA-256 digest.
///
/// # Errors
///
/// Return [`UpdateError::ChecksumMismatch`] when the digests differ.
pub fn verify_sha256_bytes(data: &[u8], expected_hex: &str) -> Result<(), UpdateError> {
    let actual = sha256_hex(data);
    if actual.eq_ignore_ascii_case(expected_hex.trim()) {
        Ok(())
    } else {
        Err(UpdateError::ChecksumMismatch)
    }
}

/// Read `path` and verify its SHA-256 digest.
///
/// # Errors
///
/// Return [`UpdateError::DownloadFailed`] when the file cannot be read and
/// [`UpdateError::ChecksumMismatch`] when the digest differs.
pub fn verify_sha256_file(path: &Path, expected_hex: &str) -> Result<(), UpdateError> {
    let data = fs::read(path).map_err(|_| UpdateError::DownloadFailed)?;
    verify_sha256_bytes(&data, expected_hex)
}

/// Verify a minisign signature over `data` with a minisign public key.
///
/// The key and signature are the text forms of `minisign.pub` and
/// `SHA256SUMS.minisig`. Both pre-hashed and legacy Ed25519 signatures are
/// accepted; the algorithm is implemented by `minisign-verify`.
///
/// # Errors
///
/// Return [`UpdateError::SignatureMismatch`] for any decode or verification
/// failure.
pub fn verify_minisign(
    data: &[u8],
    signature: &[u8],
    public_key: &[u8],
) -> Result<(), UpdateError> {
    let signature_text =
        std::str::from_utf8(signature).map_err(|_| UpdateError::SignatureMismatch)?;
    let key_text = std::str::from_utf8(public_key).map_err(|_| UpdateError::SignatureMismatch)?;
    let signature =
        Signature::decode(signature_text).map_err(|_| UpdateError::SignatureMismatch)?;
    let public_key = PublicKey::decode(key_text).map_err(|_| UpdateError::SignatureMismatch)?;
    public_key
        .verify(data, &signature, true)
        .map_err(|_| UpdateError::SignatureMismatch)
}
