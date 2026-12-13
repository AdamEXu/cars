// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/TlsDuplexChannel.kt, com/shilapi/xcertplay/transport/LockdownTlsEngineFactory.kt).

use std::sync::Arc;

use cars_core::DuplexStream;

use crate::{LockdownPairRecord, UsbError};

/// TLS client over `stream` with the pair record's host certificate, accepting the device certificate.
pub fn connect(
    stream: Arc<dyn DuplexStream>,
    pair_record: &LockdownPairRecord,
    handshake_timeout_millis: u64,
) -> Result<Arc<dyn DuplexStream>, UsbError> {
    let _ = (stream, pair_record, handshake_timeout_millis);
    unimplemented!()
}
