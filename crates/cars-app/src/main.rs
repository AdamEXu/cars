// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/Main.kt).

// T4-01 wires the modules into main() and removes this.
#![allow(dead_code)]

mod app;
mod cli;
mod config;
mod input;
mod logging;
mod stores;
mod window;

pub(crate) const ATTRIBUTION: &[&str] = &[
    "Licensed under the GNU General Public License, version 3 only.",
    "A port of ChairPlay by NumberOneBot (https://github.com/NumberOneBot/ChairPlay)",
    "and of DiPlay by shihabal3amri (https://github.com/shihabal3amri/DiPlay),",
    "which is based on xcertplay by shilapi (https://github.com/shilapi/xcertplay).",
    "Based on LIVI by Lasse Heitgres (https://github.com/f-io/LIVI)",
    "No Apple MFi key material is included.",
    "CarPlay, iPhone and AirPlay are trademarks of Apple Inc.; cars is not affiliated with Apple.",
];

fn main() {
    println!("cars {}", env!("CARGO_PKG_VERSION"));
    for line in ATTRIBUTION {
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn attribution_names_every_upstream() {
        let text = super::ATTRIBUTION.join("\n");
        for name in [
            "ChairPlay",
            "NumberOneBot",
            "DiPlay",
            "shihabal3amri",
            "xcertplay",
            "shilapi",
            "LIVI",
            "Lasse Heitgres",
        ] {
            assert!(text.contains(name), "{name}");
        }
    }
}
