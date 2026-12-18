// SPDX-License-Identifier: LicenseRef-Proprietary

//! The optional signed-keyboard delivery path (RE4 RT35).
//!
//! The source gates the path on the environment value `0`, requires the
//! resolved SkyLight symbol bundle and runs sign, then setter, then poster.
//! The three symbol roles are unresolved in the recovered evidence (Gap 42 /
//! OPEN-7), so the production bundle has no roles and degrades to a typed
//! failure instead of inventing a symbol or falling back to a global post.

use std::fmt;

/// The environment key that disables the signed path with the value `0`.
///
/// The source key is `KIMI_CU_SIGNED_KEYBOARD`; the target uses the
/// `ANTON_CU_` prefix (RD-11, OPEN-1).
pub const SIGNED_KEYBOARD_ENV: &str = "ANTON_CU_SIGNED_KEYBOARD";

/// One typed degradation of the optional signed-keyboard path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignedKeyboardError {
    /// `ANTON_CU_SIGNED_KEYBOARD=0` disables the path.
    Disabled,
    /// The signer symbol role is missing.
    MissingSigner,
    /// The setter symbol role is missing.
    MissingSetter,
    /// The poster symbol role is missing.
    MissingPoster,
    /// The signer rejected the event.
    SignFailed,
}

impl fmt::Display for SignedKeyboardError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disabled => formatter.write_str("signed keyboard disabled"),
            Self::MissingSigner => formatter.write_str("missing signed-keyboard signer symbol"),
            Self::MissingSetter => formatter.write_str("missing signed-keyboard setter symbol"),
            Self::MissingPoster => formatter.write_str("missing signed-keyboard poster symbol"),
            Self::SignFailed => formatter.write_str("signed-keyboard signer rejected the event"),
        }
    }
}

impl std::error::Error for SignedKeyboardError {}

/// One signed-keyboard delivery request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignedKeyboardRequest<'a> {
    /// The environment value of [`SIGNED_KEYBOARD_ENV`], when set.
    pub environment: Option<&'a str>,
    /// The target process id.
    pub pid: i32,
}

/// The three resolved symbol roles of the signed-keyboard path.
#[derive(Debug)]
pub struct SignedKeyboardRoles<S, T, P> {
    /// The signer role: sign the event record and return the signature.
    pub signer: Option<S>,
    /// The setter role: apply the signature to the event record.
    pub setter: Option<T>,
    /// The poster role: post the signed event to the target pid.
    pub poster: Option<P>,
}

/// Run the optional sign, setter, poster sequence with typed degradation.
///
/// # Errors
///
/// Return [`SignedKeyboardError::Disabled`] when the environment value is
/// `0`, the missing-role variant when a role is absent, or
/// [`SignedKeyboardError::SignFailed`] when the signer returns `None`.
pub fn try_signed_post<H, R, S, T, P>(
    request: SignedKeyboardRequest<'_>,
    roles: SignedKeyboardRoles<S, T, P>,
    event: &mut H,
) -> Result<(), SignedKeyboardError>
where
    S: FnOnce(&H, i32) -> Option<R>,
    T: FnOnce(&mut H, R),
    P: FnOnce(i32, &H),
{
    if request.environment == Some("0") {
        return Err(SignedKeyboardError::Disabled);
    }
    let Some(signer) = roles.signer else {
        return Err(SignedKeyboardError::MissingSigner);
    };
    let Some(setter) = roles.setter else {
        return Err(SignedKeyboardError::MissingSetter);
    };
    let Some(poster) = roles.poster else {
        return Err(SignedKeyboardError::MissingPoster);
    };
    let Some(signed) = signer(event, request.pid) else {
        return Err(SignedKeyboardError::SignFailed);
    };
    setter(event, signed);
    poster(request.pid, event);
    Ok(())
}

#[cfg(test)]
mod tests;
