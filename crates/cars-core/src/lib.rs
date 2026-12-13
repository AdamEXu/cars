// SPDX-License-Identifier: GPL-3.0-only
// Original to cars; no DiPlay or ChairPlay source.

pub mod bytes;
pub mod diag;
pub mod net;
pub mod stream;
pub mod testing;
pub mod time;
pub mod token;

pub use diag::{Diag, no_diag};
pub use stream::DuplexStream;

pub const NO_TIMEOUT_MILLIS: u64 = u64::MAX;

pub trait Closeable: Send + Sync {
    fn close(&self);
}
