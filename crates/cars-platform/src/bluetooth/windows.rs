// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/platform/windows/WindowsBluetooth.kt).

use std::sync::Arc;

use super::Bluetooth;

pub(crate) fn open() -> std::io::Result<Arc<dyn Bluetooth>> {
    unimplemented!()
}
