// SPDX-License-Identifier: GPL-3.0-only
// Original to cars; no DiPlay or ChairPlay source.

use std::sync::Arc;

pub type Diag = Arc<dyn Fn(&str) + Send + Sync>;

pub fn no_diag() -> Diag {
    Arc::new(|_| {})
}
