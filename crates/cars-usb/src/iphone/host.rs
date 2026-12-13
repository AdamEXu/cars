// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/IphoneUsbHost.kt).

use std::sync::Arc;

use crate::{UsbConfigurationDesc, UsbDeviceHandle, UsbPipe};

/// An iPhone switched to its CarPlay configuration, with the USBMUX bulk pipe open.
pub struct IphoneCarPlayDevice {
    pub device: Arc<dyn UsbDeviceHandle>,
    pub configuration: UsbConfigurationDesc,
    pub pipe: Arc<dyn UsbPipe>,
    pub serial: Option<String>,
}
