#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

#[cfg(feature = "models")]
use thiserror::Error;

#[cfg(feature = "models")]
pub mod commands;
#[cfg(feature = "models")]
pub mod constants;
#[cfg(feature = "models")]
pub mod intbuffer;
#[cfg(feature = "models")]
pub mod models;
#[cfg(feature = "models")]
mod numeric;
#[cfg(feature = "models")]
pub mod utils;

#[cfg(feature = "models")]
pub use constants::{MN2OVER, MNEMO_SUPPORTED_VERSIONS, ShotType, SurveyDirection, UnitType};
#[cfg(feature = "models")]
pub use intbuffer::IntegerBuffer;
#[cfg(feature = "models")]
pub use models::{DmpFile, Section, Shot};
#[cfg(feature = "models")]
pub use utils::{encode_int16_be, parse_tokens, split_sections, try_split_dmp_in_sections};
pub const UPSTREAM_REVISION: &str = "e2faaa1212cee210541eb729eb4e0a012762fb8e";

#[cfg(feature = "models")]
#[derive(Debug, Error)]
pub enum DmpError {
    #[error("Reading beyond the buffer")]
    Bounds,
    #[error("Can not fetch 0 or negative items")]
    InvalidCount,
    #[error("Unsupported Mnemo Version: {0}")]
    UnsupportedVersion(i64),
    #[error("{0}")]
    InvalidData(String),
    #[error("Repair is unavailable for DMP version 2")]
    RepairUnavailable,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

#[cfg(feature = "models")]
fn invalid(message: impl Into<String>) -> DmpError {
    DmpError::InvalidData(message.into())
}

/// Bounded native v5 codecs, streaming exports and survey calculations.
#[cfg(feature = "device")]
pub mod device;
