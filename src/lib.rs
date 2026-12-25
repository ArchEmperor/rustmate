pub mod command;
pub mod error;
pub mod firmware;
pub mod gpu;
pub mod machine;
pub mod model;
pub mod performance;
pub mod sensors;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
