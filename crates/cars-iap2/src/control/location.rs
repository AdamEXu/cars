// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/Iap2LocationClient.kt).

use std::collections::BTreeSet;

/// Supplies location data only while the phone has subscribed to iAP2 LocationInformation.
pub trait Iap2LocationProvider: Send + Sync {
    /// The 0xFFFA parameter ids, the sentence types the iPhone asked for; called before `start`.
    fn on_requested(&self, components: &BTreeSet<u16>) {
        let _ = components;
    }

    /// Starts location updates; whether at least one source was subscribed.
    fn start(&self) -> bool;

    fn stop(&self);

    fn latest_nmea(&self) -> Option<String>;

    fn close(&self) {
        self.stop();
    }
}
