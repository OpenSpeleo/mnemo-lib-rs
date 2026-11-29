#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

use thiserror::Error;

pub mod commands;
pub mod constants;
pub mod intbuffer;
pub mod models;
mod numeric;
pub mod utils;

pub use constants::{MN2OVER, MNEMO_SUPPORTED_VERSIONS, ShotType, SurveyDirection, UnitType};
pub use intbuffer::IntegerBuffer;
pub use models::{DmpFile, Section, Shot};
pub use utils::{encode_int16_be, parse_tokens, split_sections, try_split_dmp_in_sections};
pub const UPSTREAM_REVISION: &str = "e2faaa1212cee210541eb729eb4e0a012762fb8e";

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

fn invalid(message: impl Into<String>) -> DmpError {
    DmpError::InvalidData(message.into())
}
