use std::fmt::{self, Display, Formatter};

/// Failures the user can act on, so the tray can translate them.
#[derive(Debug)]
pub enum Error {
    UnsupportedModel(String),
    FirmwareUnavailable(String),
    EcoUnsupported,
    EcoNeedsDynamicMux,
    ExternalDisplay,
    DgpuBusy(Vec<String>),
    DgpuStillOn,
    DgpuMissing,
}

impl std::error::Error for Error {}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Self::UnsupportedModel(name) => write!(f, "unsupported model: {name}"),
            Self::FirmwareUnavailable(reason) => {
                write!(f, "firmware unavailable, run as administrator: {reason}")
            }
            Self::EcoUnsupported => write!(f, "firmware cannot power off the dGPU"),
            Self::EcoNeedsDynamicMux => write!(f, "MUX is set to dGPU only"),
            Self::ExternalDisplay => write!(f, "external display is connected"),
            Self::DgpuBusy(apps) => write!(
                f,
                "close these apps first, they use the dGPU: {}",
                apps.join(", ")
            ),
            Self::DgpuStillOn => {
                write!(f, "dGPU is still on, run `rustmate gpu optimus` to restore")
            }
            Self::DgpuMissing => write!(f, "dGPU did not come back, retry or reboot"),
        }
    }
}
