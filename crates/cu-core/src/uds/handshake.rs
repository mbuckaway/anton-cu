// SPDX-License-Identifier: LicenseRef-Proprietary

//! The handshake helpers: the constant-time token compare and the service
//! identity digest.

use std::path::Path;

use sha2::{Digest, Sha256};

/// The length of a lowercase hex SHA-256 digest.
const SHA256_HEX_LEN: usize = 64;

/// Return the lowercase hex SHA-256 digest of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(SHA256_HEX_LEN);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// Return the lowercase hex SHA-256 of the file at `path`, or `None` when it
/// cannot be read.
#[must_use]
pub fn file_sha256(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(sha256_hex(&bytes))
}

/// Return the lowercase hex SHA-256 of the running executable, or `None` when
/// it cannot be read.
#[must_use]
pub fn executable_sha256() -> Option<String> {
    let path = std::env::current_exe().ok()?;
    file_sha256(&path)
}

/// Compare two byte slices in constant time over their contents.
///
/// The lengths are compared first. A length difference returns false without
/// reading either slice. Otherwise one accumulator XORs every byte pair and
/// the loop visits the full length, whatever the contents (protocol rule 9).
#[must_use]
pub fn secure_eq(left: &[u8], right: &[u8]) -> bool {
    secure_eq_visiting(left, right, &mut |_| {})
}

/// Compare two byte slices, reporting each compared byte index.
///
/// The wrapper `secure_eq` passes a no-op visitor. A test passes a counter to
/// prove that the loop visits every byte and never exits on the first
/// difference.
pub(crate) fn secure_eq_visiting(left: &[u8], right: &[u8], visit: &mut impl FnMut(usize)) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (index, (left_byte, right_byte)) in left.iter().zip(right.iter()).enumerate() {
        visit(index);
        difference |= left_byte ^ right_byte;
    }
    difference == 0
}

#[cfg(test)]
mod tests;
