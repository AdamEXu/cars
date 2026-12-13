// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/AirPlayInfoPlist.kt).

use cars_plist::Dict;

use crate::AirPlayConfig;

const CARPLAY_FEATURES: u64 = 0x61_5653_aee2;
const CARPLAY_AUDIO_FEATURES: u64 = 0x100_0454_0a00;
const CARPLAY_FEATURES_NO_AUDIO: u64 = CARPLAY_FEATURES & !CARPLAY_AUDIO_FEATURES;

pub struct AirPlayInfoPlist;

impl AirPlayInfoPlist {
    pub const MAIN_UUID: &'static str = "b7e6c5a0-1111-4000-8000-000000000001";
    pub const ALT_UUID: &'static str = "b7e6c5a0-2222-4000-8000-000000000002";
    pub const DOCK_EDGE_BOTTOM: i32 = 1;
    pub const DOCK_EDGE_DRIVER_SIDE: i32 = 2;

    /// Discovery and /info must describe the same receiver capabilities.
    pub fn features(config: &AirPlayConfig) -> u64 {
        if config.disable_audio_output {
            CARPLAY_FEATURES_NO_AUDIO
        } else {
            CARPLAY_FEATURES
        }
    }

    pub fn build(config: &AirPlayConfig) -> Dict {
        let _ = config;
        unimplemented!()
    }

    pub fn view_area_command(index: usize, area_count: usize) -> Dict {
        let _ = (index, area_count);
        unimplemented!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AirPlayDisplayConfig;

    #[test]
    fn features_drop_audio_bits_when_audio_output_is_disabled() {
        let config = AirPlayConfig::new("cars", "id", "mac", "1", AirPlayDisplayConfig::new(800, 480));
        assert_eq!(AirPlayInfoPlist::features(&config), 0x615653aee2);
        let silent = AirPlayConfig {
            disable_audio_output: true,
            ..config
        };
        assert_eq!(AirPlayInfoPlist::features(&silent), 0x615653aee2 & !0x10004540a00);
    }
}
