//! Survey shots, sections and the root-array DMP file model.
use crate::{DmpError, IntegerBuffer, constants::*, invalid, numeric::*, utils::*};
use serde::{Deserialize, Serialize};
use std::{fmt::Write, fs, path::Path};
use time::{Date, Month, OffsetDateTime, PlainDateTime, macros::format_description};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ShotWire")]
pub struct Shot {
    #[serde(rename = "type")]
    pub shot_type: ShotType,
    pub head_in: f64,
    pub head_out: f64,
    pub length: f64,
    pub depth_in: f64,
    pub depth_out: f64,
    pub pitch_in: f64,
    pub pitch_out: f64,
    pub marker_idx: i64,
    pub left: Option<f64>,
    pub right: Option<f64>,
    pub up: Option<f64>,
    pub down: Option<f64>,
    pub temperature: Option<f64>,
    pub hours: Option<u8>,
    pub minutes: Option<u8>,
    pub seconds: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShotWire {
    #[serde(rename = "type")]
    shot_type: ShotType,
    #[serde(deserialize_with = "float")]
    head_in: f64,
    #[serde(deserialize_with = "float")]
    head_out: f64,
    #[serde(deserialize_with = "nonnegative_numeric")]
    length: f64,
    #[serde(deserialize_with = "nonnegative_numeric")]
    depth_in: f64,
    #[serde(deserialize_with = "nonnegative_numeric")]
    depth_out: f64,
    #[serde(deserialize_with = "float")]
    pitch_in: f64,
    #[serde(deserialize_with = "float")]
    pitch_out: f64,
    #[serde(deserialize_with = "integer")]
    marker_idx: i64,
    #[serde(default, deserialize_with = "optional_float")]
    left: Option<f64>,
    #[serde(default, deserialize_with = "optional_float")]
    right: Option<f64>,
    #[serde(default, deserialize_with = "optional_float")]
    up: Option<f64>,
    #[serde(default, deserialize_with = "optional_float")]
    down: Option<f64>,
    #[serde(default, deserialize_with = "optional_float")]
    temperature: Option<f64>,
    #[serde(default, deserialize_with = "optional_byte")]
    hours: Option<u8>,
    #[serde(default, deserialize_with = "optional_byte")]
    minutes: Option<u8>,
    #[serde(default, deserialize_with = "optional_byte")]
    seconds: Option<u8>,
}

impl TryFrom<ShotWire> for Shot {
    type Error = DmpError;
    fn try_from(v: ShotWire) -> Result<Self, Self::Error> {
        let shot = Self {
            shot_type: v.shot_type,
            head_in: v.head_in,
            head_out: v.head_out,
            length: v.length,
            depth_in: v.depth_in,
            depth_out: v.depth_out,
            pitch_in: v.pitch_in,
            pitch_out: v.pitch_out,
            marker_idx: v.marker_idx,
            left: v.left,
            right: v.right,
            up: v.up,
            down: v.down,
            temperature: v.temperature,
            hours: v.hours,
            minutes: v.minutes,
            seconds: v.seconds,
        };
        shot.validate()?;
        Ok(shot)
    }
}

impl Shot {
    pub fn validate(&self) -> Result<(), DmpError> {
        if self.marker_idx < 0 {
            return Err(invalid("Marker must be nonnegative"));
        }
        for n in [self.head_in, self.head_out] {
            if !(0.0..360.0).contains(&n) {
                return Err(invalid("Heading must be in [0, 360)"));
            }
        }
        for n in [self.depth_in, self.depth_out] {
            if !(0.0..=1000.0).contains(&n) {
                return Err(invalid("Depth must be in [0, 1000]"));
            }
        }
        for n in [self.pitch_in, self.pitch_out] {
            if !(-90.0..=90.0).contains(&n) {
                return Err(invalid("Pitch must be in [-90, 90]"));
            }
        }
        for n in [Some(self.length), self.left, self.right, self.up, self.down]
            .into_iter()
            .flatten()
        {
            if n.is_nan() || n < 0.0 {
                return Err(invalid("Distance must be nonnegative"));
            }
        }
        if self
            .temperature
            .is_some_and(|n| !(-50.0..50.0).contains(&n))
        {
            return Err(invalid("Temperature must be in [-50, 50)"));
        }
        if self.hours.is_some_and(|n| n >= 24)
            || self.minutes.is_some_and(|n| n >= 60)
            || self.seconds.is_some_and(|n| n >= 60)
        {
            return Err(invalid("Invalid shot time"));
        }
        Ok(())
    }

    pub fn end_of_survey() -> Self {
        Self {
            shot_type: ShotType::EndOfSurvey,
            head_in: 0.0,
            head_out: 0.0,
            length: 0.0,
            depth_in: 0.0,
            depth_out: 0.0,
            pitch_in: 0.0,
            pitch_out: 0.0,
            marker_idx: 0,
            left: None,
            right: None,
            up: None,
            down: None,
            temperature: None,
            hours: None,
            minutes: None,
            seconds: None,
        }
    }

    pub fn from_tokens(version: u8, tokens: &[i64]) -> Result<Self, DmpError> {
        supported(version)?;
        let mut b = IntegerBuffer::borrowed(tokens);
        if version >= 5 {
            expect(&mut b, &SHOT_START)?;
        }
        let mut s = Self::end_of_survey();
        s.shot_type = b.read_one()?.try_into()?;
        s.head_in = b.read_int16_be()? as f64 / 10.0;
        s.head_out = b.read_int16_be()? as f64 / 10.0;
        s.length = (b.read_int16_be()? as f64 / 100.0).max(0.0);
        s.depth_in = (b.read_int16_be()? as f64 / 100.0).max(0.0);
        s.depth_out = (b.read_int16_be()? as f64 / 100.0).max(0.0);
        s.pitch_in = b.read_int16_be()? as f64 / 10.0;
        s.pitch_out = b.read_int16_be()? as f64 / 10.0;
        if version >= 4 {
            s.left = Some(b.read_int16_be()? as f64 / 100.0);
            s.right = Some(b.read_int16_be()? as f64 / 100.0);
            s.up = Some(b.read_int16_be()? as f64 / 100.0);
            s.down = Some(b.read_int16_be()? as f64 / 100.0);
            // Preserves the reference reader's >=4 gate (writer uses >=3).
            s.temperature = Some(b.read_int16_be()? as f64 / 10.0);
            s.hours = Some(byte(b.read_one()?)?);
            s.minutes = Some(byte(b.read_one()?)?);
            s.seconds = Some(byte(b.read_one()?)?);
        }
        s.marker_idx = b.read_one()?;
        if version >= 5 {
            expect(&mut b, &SHOT_END)?;
        }
        s.validate()?;
        Ok(s)
    }

    pub fn to_tokens(&self, version: u8) -> Result<Vec<i64>, DmpError> {
        supported(version)?;
        let mut out = Vec::new();
        if version >= 5 {
            out.extend(SHOT_START);
        }
        out.push(self.shot_type as i64);
        for value in [
            self.head_in * 10.0,
            self.head_out * 10.0,
            self.length * 100.0,
            self.depth_in * 100.0,
            self.depth_out * 100.0,
            self.pitch_in * 10.0,
            self.pitch_out * 10.0,
        ] {
            out.extend(encode_int16_be(value)?);
        }
        if version >= 4 {
            for value in [self.left, self.right, self.up, self.down] {
                out.extend(encode_int16_be(value.unwrap_or(0.0) * 100.0)?);
            }
        }
        if version >= 3 {
            out.extend(encode_int16_be(self.temperature.unwrap_or(0.0) * 10.0)?);
            out.extend([
                i64::from(self.hours.unwrap_or(0)),
                i64::from(self.minutes.unwrap_or(0)),
                i64::from(self.seconds.unwrap_or(0)),
            ]);
        }
        out.push(self.marker_idx);
        if version >= 5 {
            out.extend(SHOT_END);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SectionWire")]
pub struct Section {
    #[serde(with = "date_format")]
    pub date: PlainDateTime,
    pub direction: SurveyDirection,
    pub name: String,
    pub shots: Vec<Shot>,
    pub version: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionWire {
    #[serde(with = "date_format")]
    date: PlainDateTime,
    direction: SurveyDirection,
    name: String,
    shots: Vec<Shot>,
    version: u8,
}

impl TryFrom<SectionWire> for Section {
    type Error = DmpError;
    fn try_from(v: SectionWire) -> Result<Self, Self::Error> {
        let section = Self {
            date: v.date,
            direction: v.direction,
            name: v.name,
            shots: v.shots,
            version: v.version,
        };
        section.validate()?;
        Ok(section)
    }
}

mod date_format {
    use super::*;
    pub fn serialize<S: serde::Serializer>(date: &PlainDateTime, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&format_args!(
            "{} {:02}:{:02}",
            date.date(),
            date.hour(),
            date.minute()
        ))
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<PlainDateTime, D::Error> {
        let input = String::deserialize(d)?;
        let year = input.split_once('-').map(|(year, _)| year).unwrap_or("");
        if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) || year == "0000" {
            return Err(serde::de::Error::custom(
                "Expected a four-digit calendar year in 0001..9999",
            ));
        }
        let (day, clock) = input
            .split_once(char::is_whitespace)
            .ok_or_else(|| serde::de::Error::custom("Expected a date and time"))?;
        let day = Date::parse(
            day,
            format_description!("[year]-[month padding:none]-[day padding:none]"),
        )
        .map_err(serde::de::Error::custom)?;
        let clock = time::Time::parse(
            clock.trim_start(),
            format_description!("[hour padding:none]:[minute padding:none]"),
        )
        .map_err(serde::de::Error::custom)?;
        Ok(day.with_time(clock))
    }
}

impl Section {
    pub fn validate(&self) -> Result<(), DmpError> {
        supported(self.version)?;
        if self.name.chars().count() != 3 {
            return Err(invalid("Section name must have three characters"));
        }
        if self.shots.is_empty() {
            return Err(invalid("Section must have at least one shot"));
        }
        for shot in &self.shots {
            shot.validate()?;
        }
        Ok(())
    }

    pub fn from_tokens(tokens: &[i64]) -> Result<Self, DmpError> {
        Self::decode(tokens, None)
    }

    /// Decode an individual section while ignoring its recorded date, as in
    /// Python's Section.from_dmp(uncorrupt=True). File repair supplies midnight.
    pub fn from_tokens_uncorrupt(tokens: &[i64]) -> Result<Self, DmpError> {
        let now = OffsetDateTime::now_local().map_err(|e| invalid(e.to_string()))?;
        Self::decode(tokens, Some(now.date().with_time(now.time())))
    }

    fn decode(tokens: &[i64], repair_date: Option<PlainDateTime>) -> Result<Self, DmpError> {
        let mut b = IntegerBuffer::borrowed(tokens);
        let version = byte(b.read_one()?)?;
        supported(version)?;
        if version > 2 {
            expect(&mut b, &SECTION_START)?;
        }
        let date_tokens = b.read(5)?;
        let date = if let Some(date) = repair_date {
            date
        } else {
            let year = date_tokens[0]
                .checked_add(2000)
                .ok_or_else(|| invalid("Invalid year"))?;
            if !(2016..2100).contains(&year) {
                return Err(invalid("Invalid year"));
            }
            // The pinned Python decoder excludes day 31. Preserve this behavior.
            if !(1..31).contains(&date_tokens[2]) {
                return Err(invalid("Invalid day"));
            }
            // Validate the original integers before narrowing: otherwise a
            // malformed token such as 2^32+1 silently becomes January.
            if !(1..13).contains(&date_tokens[1]) {
                return Err(invalid("Invalid month"));
            }
            if !(0..24).contains(&date_tokens[3]) {
                return Err(invalid("Invalid hour"));
            }
            if !(0..60).contains(&date_tokens[4]) {
                return Err(invalid("minute must be in 0..59"));
            }
            Month::try_from(date_tokens[1] as u8)
                .and_then(|month| {
                    Date::from_calendar_date(year as i32, month, date_tokens[2] as u8)
                })
                .and_then(|d| d.with_hms(date_tokens[3] as u8, date_tokens[4] as u8, 0))
                .map_err(|_| invalid("Invalid section date/time"))?
        };
        let name = b
            .read(3)?
            .into_iter()
            .map(|n| {
                u32::try_from(n)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| invalid("Invalid name character"))
            })
            .collect::<Result<String, _>>()?;
        let direction = match b.read_one()? {
            0 => SurveyDirection::In,
            1 => SurveyDirection::Out,
            _ => return Err(invalid("Invalid survey direction")),
        };
        let length = match version {
            2 => 16,
            3 => 21,
            4 => 29,
            5 => 35,
            _ => unreachable!(),
        };
        let mut shots = Vec::new();
        // The reference stops on a short final record (including a file trailer).
        if b.remaining() / length >= 900_000 {
            return Err(invalid("Section contains 900,000 or more complete shots"));
        }
        while b.remaining() >= length {
            shots.push(Shot::from_tokens(version, b.read_slice(length as isize)?)?);
        }
        let section = Self {
            date,
            direction,
            name,
            shots,
            version,
        };
        section.validate()?;
        Ok(section)
    }

    pub fn to_tokens(&self) -> Result<Vec<i64>, DmpError> {
        supported(self.version)?;
        let mut out = vec![i64::from(self.version)];
        if self.version > 2 {
            out.extend(SECTION_START);
        }
        out.extend([
            i64::from(self.date.year().rem_euclid(100)),
            i64::from(self.date.month() as u8),
            i64::from(self.date.day()),
            i64::from(self.date.hour()),
            i64::from(self.date.minute()),
        ]);
        let name: Vec<_> = self.name.chars().collect();
        if name.len() < 3 {
            return Err(invalid("Section name is too short"));
        }
        out.extend(name[..3].iter().map(|c| i64::from(u32::from(*c))));
        out.push(match self.direction {
            SurveyDirection::In => 0,
            SurveyDirection::Out => 1,
        });
        for shot in &self.shots {
            out.extend(shot.to_tokens(self.version)?);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DmpFile {
    pub sections: Vec<Section>,
}

impl DmpFile {
    pub fn from_dmp(path: impl AsRef<Path>) -> Result<Self, DmpError> {
        Self::parse(&fs::read_to_string(path)?)
    }

    pub fn from_dmp_repair(path: impl AsRef<Path>, date: Date) -> Result<Self, DmpError> {
        Self::parse_repair(&fs::read_to_string(path)?, date)
    }

    pub fn write_dmp(&self, path: impl AsRef<Path>) -> Result<(), DmpError> {
        Ok(fs::write(path, self.to_dmp()?)?)
    }

    pub fn write_json(&self, path: impl AsRef<Path>) -> Result<(), DmpError> {
        Ok(fs::write(path, self.to_json()?)?)
    }

    pub fn parse(text: &str) -> Result<Self, DmpError> {
        Self::from_tokens(&parse_tokens(text)?)
    }

    pub fn from_tokens(tokens: &[i64]) -> Result<Self, DmpError> {
        Ok(Self {
            sections: split_sections(tokens)?
                .into_iter()
                .map(Section::from_tokens)
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn parse_repair(text: &str, date: Date) -> Result<Self, DmpError> {
        Self::repair_tokens(&parse_tokens(text)?, date)
    }

    /// Recover v5 sections from their headers and supply a date for damaged headers.
    pub fn repair_tokens(tokens: &[i64], date: Date) -> Result<Self, DmpError> {
        let mut sections = Vec::new();
        for segment in try_split_dmp_in_sections(tokens)? {
            let mut section = Section::decode(segment, Some(date.midnight()))?;
            if section
                .shots
                .last()
                .is_some_and(|s| s.shot_type != ShotType::EndOfSurvey)
            {
                section.shots.push(Shot::end_of_survey());
            }
            sections.push(section);
        }
        Ok(Self { sections })
    }

    pub fn from_json(json: &str) -> Result<Self, DmpError> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn to_json(&self) -> Result<String, DmpError> {
        let mut value = serde_json::to_value(self)?;
        value.sort_all_objects();
        Ok(serde_json::to_string_pretty(&value)? + "\n")
    }

    pub fn to_tokens(&self) -> Result<Vec<i64>, DmpError> {
        let first = self
            .sections
            .first()
            .ok_or_else(|| invalid("Cannot encode an empty DMP file"))?;
        let mut out = Vec::new();
        for section in &self.sections {
            out.extend(section.to_tokens()?);
        }
        if first.version > 2 {
            out.extend(MN2OVER);
        }
        Ok(out)
    }

    pub fn to_dmp(&self) -> Result<String, DmpError> {
        let mut output = String::new();
        for token in self.to_tokens()? {
            write!(output, "{token};").expect("writing to a String");
        }
        output.push('\n');
        Ok(output)
    }
}

fn supported(version: u8) -> Result<(), DmpError> {
    if MNEMO_SUPPORTED_VERSIONS.contains(&version) {
        Ok(())
    } else {
        Err(DmpError::UnsupportedVersion(i64::from(version)))
    }
}
fn expect(buffer: &mut IntegerBuffer, expected: &[i64]) -> Result<(), DmpError> {
    if buffer.read_slice(expected.len() as isize)? == expected {
        Ok(())
    } else {
        Err(invalid("Invalid magic sequence"))
    }
}
fn byte(value: i64) -> Result<u8, DmpError> {
    value
        .try_into()
        .map_err(|_| invalid("Value outside byte range"))
}
