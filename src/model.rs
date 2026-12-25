use serde::Deserialize;

use crate::Result;
use crate::error::Error;
use crate::performance::{Mode, Power, Profile};

const MODELS: [&str; 1] = [include_str!("../models/aero-x16-2wh.toml")];

/// Everything that differs between laptops with the same firmware interface.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    name: String,
    pub max_fan_duty: u8,
    charger: ChargerProfiles,
    battery: BatteryProfiles,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChargerProfiles {
    silent: Profile,
    balance: Profile,
    performance: Profile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BatteryProfiles {
    silent: Profile,
    balance: Profile,
}

impl Model {
    pub fn find(name: &str) -> Result<Self> {
        for source in MODELS {
            let model: Self = toml::from_str(source)?;
            if model.name == name {
                return Ok(model);
            }
        }
        Err(Error::UnsupportedModel(name.into()).into())
    }

    pub fn profile(&self, mode: Mode, power: Power) -> &Profile {
        match (power, mode.available_on(power)) {
            (Power::Charger, Mode::Silent) => &self.charger.silent,
            (Power::Charger, Mode::Balance) => &self.charger.balance,
            (Power::Charger, Mode::Performance) => &self.charger.performance,
            (Power::BatteryOrUsbC, Mode::Silent) => &self.battery.silent,
            (Power::BatteryOrUsbC, _) => &self.battery.balance,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_file_is_valid() {
        for source in MODELS {
            toml::from_str::<Model>(source).unwrap();
        }
    }

    #[test]
    fn performance_falls_back_to_balance_without_charger() {
        let model = Model::find("GIGABYTE AERO X16 2WH").unwrap();
        let power = Power::BatteryOrUsbC;
        assert_eq!(
            model.profile(Mode::Performance, power),
            model.profile(Mode::Balance, power)
        );
    }

    #[test]
    fn aero_x16_2wh_limits_match_gimate() {
        let model = Model::find("GIGABYTE AERO X16 2WH").unwrap();
        let limits = |mode, power, hot| {
            let l = model.profile(mode, power).cpu_limits(hot);
            [l.fppt, l.sppt, l.spl]
        };
        let charger = |mode, hot| limits(mode, Power::Charger, hot);
        assert_eq!(charger(Mode::Silent, false), [65, 65, 20]);
        assert_eq!(charger(Mode::Silent, true), [65, 45, 20]);
        assert_eq!(charger(Mode::Balance, false), [80, 65, 25]);
        assert_eq!(charger(Mode::Balance, true), [80, 65, 25]);
        assert_eq!(charger(Mode::Performance, false), [80, 80, 25]);
        assert_eq!(charger(Mode::Performance, true), [80, 65, 25]);
        assert_eq!(
            limits(Mode::Silent, Power::BatteryOrUsbC, false),
            [30, 30, 15]
        );
        assert_eq!(
            limits(Mode::Balance, Power::BatteryOrUsbC, false),
            [54, 54, 20]
        );
    }
}
