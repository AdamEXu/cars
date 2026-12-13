// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/LockdownPairingClient.kt).

/// Typed pairing failures; their messages never include pairing keys, certificates or escrow data.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LockdownPairingError {
    #[error("Lockdown pairing was cancelled")]
    Cancelled,
    #[error("Lockdown pairing timed out")]
    TimedOut,
    #[error("The user denied Lockdown pairing")]
    UserDeniedPairing,
    #[error("The iPhone is password protected")]
    PasswordProtected,
    #[error("Lockdown pairing failed: {code}")]
    RemoteError { code: String },
    #[error("Invalid Lockdown pairing response: {0}")]
    InvalidResponse(String),
}

/// Lockdown pairing over a plist channel to lockdownd.
pub struct LockdownPairingClient {
    _private: (),
}
