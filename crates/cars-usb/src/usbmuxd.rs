// SPDX-License-Identifier: GPL-3.0-only
// Original to cars; no DiPlay or ChairPlay source.

use std::net::SocketAddr;
use std::path::PathBuf;

/// Where the system usbmuxd listens.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum UsbmuxdAddr {
    UnixSocket(PathBuf),
    Tcp(SocketAddr),
}

impl Default for UsbmuxdAddr {
    /// The platform's usual address: /var/run/usbmuxd on Unix, 127.0.0.1:27015 on Windows.
    fn default() -> Self {
        unimplemented!()
    }
}
