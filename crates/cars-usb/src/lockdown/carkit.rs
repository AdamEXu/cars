// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/LockdownCarKitClient.kt).

/// Opens com.apple.carkit.service through lockdownd: StartSession with TLS, then StartService.
pub struct LockdownCarKitClient {
    _private: (),
}
