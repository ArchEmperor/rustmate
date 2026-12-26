use rustmate::performance::Mode;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Preset {
    pub name: String,
    pub mode: Mode,
    /// `None` leaves the GPU as it is.
    pub gpu: Option<Gpu>,
    pub max_fans: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Gpu {
    Optimus,
    Eco,
}
