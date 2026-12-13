// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/Iap2VehicleStatus.kt).

/// One reading of an electric vehicle's range and charge, as CarPlay's VehicleStatusUpdate carries it.
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleStatusSnapshot {
    pub range_km: i32,
    pub range_warning: bool,
    pub battery_percent: f64,
    pub current_charge_wh: Option<i64>,
    pub max_charge_wh: Option<i64>,
    pub max_range_km: i32,
    pub charging: bool,
}

/// Supplies the vehicle's status for CarPlay; None while no reading is available.
pub trait VehicleStatusProvider: Send + Sync {
    fn snapshot(&self) -> Option<VehicleStatusSnapshot>;
}

impl<F: Fn() -> Option<VehicleStatusSnapshot> + Send + Sync> VehicleStatusProvider for F {
    fn snapshot(&self) -> Option<VehicleStatusSnapshot> {
        self()
    }
}

/// The charging inlets the car declares, as iAP2 SupportedChargingConnectors values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EvChargingConnectors {
    /// CCS2 (DC) and Mennekes / Type 2 (AC).
    #[default]
    Ccs2Type2,
    /// GB/T DC and AC.
    GbT,
    /// CCS1 (DC) and J1772 (AC).
    Ccs1J1772,
}

impl EvChargingConnectors {
    pub fn wire_values(self) -> &'static [u8] {
        match self {
            Self::Ccs2Type2 => &[1, 4],
            Self::GbT => &[5, 6],
            Self::Ccs1J1772 => &[0, 2],
        }
    }
}
