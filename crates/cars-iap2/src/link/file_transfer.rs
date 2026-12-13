// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/Iap2FileTransferReceiver.kt).

use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iap2ArtworkTransfer {
    pub id: u8,
    pub bytes: Vec<u8>,
}

pub type ArtworkSink = Arc<dyn Fn(Iap2ArtworkTransfer) + Send + Sync>;
