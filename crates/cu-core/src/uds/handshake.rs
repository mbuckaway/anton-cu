// SPDX-License-Identifier: LicenseRef-Proprietary

//! The constant-time token compare.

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
