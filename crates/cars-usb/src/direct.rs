// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/orchestration/CarPlayController.kt).

use std::path::Path;
use std::sync::Arc;

use cars_core::Diag;

use crate::{UsbError, UsbHost, WiredAttachment};

/// The DirectUsb strategy: mode switch, CarPlay configuration, our own USBMUX and userspace NCM.
pub fn attach_direct(host: Arc<dyn UsbHost>, store_dir: &Path, diag: Diag) -> Result<WiredAttachment, UsbError> {
    let _ = (host, store_dir, diag);
    unimplemented!()
}
