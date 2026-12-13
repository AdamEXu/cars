// SPDX-License-Identifier: GPL-3.0-only
// Original to cars; no DiPlay or ChairPlay source.

use cars_core::Diag;

use crate::{SystemNcmLookup, UsbError, UsbmuxdAddr, WiredAttachment};

/// The SystemUsbmuxd strategy: the OS keeps the device; we use its usbmuxd, pair record and NCM interface.
pub fn attach_system(usbmuxd: UsbmuxdAddr, ncm: &dyn SystemNcmLookup, diag: Diag) -> Result<WiredAttachment, UsbError> {
    let _ = (usbmuxd, ncm, diag);
    unimplemented!()
}
