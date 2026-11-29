//! Record versions, numeric codes and delimiters used in DMP files.
use crate::{DmpError, invalid};
use serde::{Deserialize, Serialize};

pub const MNEMO_SUPPORTED_VERSIONS: [u8; 4] = [2, 3, 4, 5];
pub const MN2OVER: [i64; 7] = [77, 78, 50, 79, 118, 101, 114];
pub const SECTION_START: [i64; 3] = [68, 89, 101];
pub const SHOT_START: [i64; 3] = [57, 67, 77];
pub const SHOT_END: [i64; 3] = [95, 25, 35];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum UnitType {
    Metric = 0,
    Imperial = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "EnumInput")]
pub enum SurveyDirection {
    #[serde(rename = "IN")]
    In,
    #[serde(rename = "OUT")]
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "EnumInput")]
pub enum ShotType {
    #[serde(rename = "CSA")]
    Csa,
    #[serde(rename = "CSB")]
    Csb,
    #[serde(rename = "STANDARD")]
    Standard,
    #[serde(rename = "END_OF_SURVEY")]
    EndOfSurvey,
}

// Python's before-validators resolve string names; integer values reach
// IntEnum validation. Numeric strings remain names, not decimal coercions.
#[derive(Deserialize)]
#[serde(untagged)]
enum EnumInput {
    Name(String),
    #[serde(deserialize_with = "crate::numeric::integer")]
    Integer(i64),
}

impl TryFrom<EnumInput> for SurveyDirection {
    type Error = DmpError;
    fn try_from(value: EnumInput) -> Result<Self, Self::Error> {
        match value {
            EnumInput::Name(name) => match name.as_str() {
                "IN" => Ok(Self::In),
                "OUT" => Ok(Self::Out),
                _ => Err(invalid("Invalid survey direction")),
            },
            EnumInput::Integer(0) => Ok(Self::In),
            EnumInput::Integer(1) => Ok(Self::Out),
            EnumInput::Integer(_) => Err(invalid("Invalid survey direction")),
        }
    }
}

impl TryFrom<EnumInput> for ShotType {
    type Error = DmpError;
    fn try_from(value: EnumInput) -> Result<Self, Self::Error> {
        match value {
            EnumInput::Name(name) => match name.as_str() {
                "CSA" => Ok(Self::Csa),
                "CSB" => Ok(Self::Csb),
                "STANDARD" => Ok(Self::Standard),
                "END_OF_SURVEY" => Ok(Self::EndOfSurvey),
                _ => Err(invalid("Invalid shot type")),
            },
            EnumInput::Integer(value) => Self::try_from(value),
        }
    }
}

impl TryFrom<i64> for ShotType {
    type Error = DmpError;
    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Csa),
            1 => Ok(Self::Csb),
            2 => Ok(Self::Standard),
            3 => Ok(Self::EndOfSurvey),
            _ => Err(invalid("Invalid shot type")),
        }
    }
}
