// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/PairingStore.kt).

use std::sync::Arc;

pub type PairingSaveHook = Arc<dyn Fn(&str, &[u8]) + Send + Sync>;

/// Store of paired controllers keyed by their identifier, holding each one's long-term Ed25519 public key.
pub struct PairingStore {
    _private: (),
}

impl PairingStore {
    pub fn new(on_save: Option<PairingSaveHook>) -> Self {
        let _ = on_save;
        unimplemented!()
    }

    pub fn save(&self, identifier: &str, long_term_public_key: &[u8]) {
        let _ = (identifier, long_term_public_key);
        unimplemented!()
    }

    pub fn get(&self, identifier: &str) -> Option<Vec<u8>> {
        let _ = identifier;
        unimplemented!()
    }

    pub fn clear(&self) {
        unimplemented!()
    }
}
