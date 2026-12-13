// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/AirPlayIdentity.kt).

use cars_crypto::RandomSource;

/// Long-term Ed25519 identity of the CarPlay accessory, persisted by the caller.
#[derive(Clone, PartialEq, Eq)]
pub struct AirPlayIdentity {
    pub private_key: [u8; 32],
    pub public_key: [u8; 32],
    pub pairing_id: String,
}

impl AirPlayIdentity {
    pub fn public_key_hex(&self) -> String {
        cars_core::bytes::to_hex_string(&self.public_key)
    }

    pub fn generate(rng: &dyn RandomSource) -> Self {
        let _ = rng;
        unimplemented!()
    }
}

impl std::fmt::Debug for AirPlayIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AirPlayIdentity")
            .field("public_key", &self.public_key_hex())
            .field("pairing_id", &self.pairing_id)
            .finish_non_exhaustive()
    }
}
