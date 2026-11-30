//! JSON file schema used by OpenSpeleo's DMPFile: sorted fields, two-space
//! indentation and a final newline. The serializer borrows one section and
//! decodes one native v5 shot at a time, independently of archive capacity.
use super::ExportError;
use super::NativeImage;
use super::SECTION_BYTES;
use super::SHOT_BYTES;
use serde::Serialize;
use serde::Serializer;
use serde::ser::Error as _;
use serde::ser::SerializeSeq;
use std::io;
use std::io::Write;
use time::{Date, Month};

#[derive(Serialize)]
struct Section<'a> {
    date: String,
    direction: &'static str,
    name: String,
    shots: Shots<'a>,
    version: u8,
}

struct Shots<'a>(&'a [u8]);

#[derive(Serialize)]
struct Shot {
    depth_in: f64,
    depth_out: f64,
    down: f64,
    head_in: f64,
    head_out: f64,
    hours: u8,
    left: f64,
    length: f64,
    marker_idx: u8,
    minutes: u8,
    pitch_in: f64,
    pitch_out: f64,
    right: f64,
    seconds: u8,
    temperature: f64,
    #[serde(rename = "type")]
    kind: &'static str,
    up: f64,
}

impl Shot {
    fn decode(record: &[u8]) -> Result<Self, &'static str> {
        let unsigned = |at: usize| f64::from(u16::from_be_bytes([record[at], record[at + 1]]));
        let signed = |at: usize| f64::from(i16::from_be_bytes([record[at], record[at + 1]]));
        let kind = *["CSA", "CSB", "STANDARD", "END_OF_SURVEY"]
            .get(usize::from(record[3]))
            .ok_or("invalid native shot type")?;
        let shot = Self {
            // OpenSpeleo's Shot model normalizes negative depths to zero.
            depth_in: (signed(10) / 100.0).max(0.0),
            depth_out: (signed(12) / 100.0).max(0.0),
            down: unsigned(24) / 100.0,
            head_in: unsigned(4) / 10.0,
            head_out: unsigned(6) / 10.0,
            hours: record[28],
            left: unsigned(18) / 100.0,
            length: unsigned(8) / 100.0,
            marker_idx: record[31],
            minutes: record[29],
            pitch_in: signed(14) / 10.0,
            pitch_out: signed(16) / 10.0,
            right: unsigned(20) / 100.0,
            seconds: record[30],
            temperature: signed(26) / 10.0,
            kind,
            up: unsigned(22) / 100.0,
        };
        if shot.head_in >= 360.0
            || shot.head_out >= 360.0
            || !(-90.0..=90.0).contains(&shot.pitch_in)
            || !(-90.0..=90.0).contains(&shot.pitch_out)
            || !(-50.0..50.0).contains(&shot.temperature)
            || shot.hours >= 24
            || shot.minutes >= 60
            || shot.seconds >= 60
        {
            return Err("native shot outside JSON schema limits");
        }
        Ok(shot)
    }
}

impl Serialize for Shots<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut list = serializer.serialize_seq(Some(self.0.len() / SHOT_BYTES))?;
        for raw in self.0.as_chunks::<SHOT_BYTES>().0.iter() {
            list.serialize_element(&Shot::decode(raw).map_err(S::Error::custom)?)?;
        }
        list.end()
    }
}

pub(super) fn write(image: &NativeImage<'_>, output: &mut impl Write) -> Result<(), ExportError> {
    let invalid = |reason| io::Error::new(io::ErrorKind::InvalidData, reason);
    let mut serializer = serde_json::Serializer::pretty(&mut *output);
    let mut sections = serializer.serialize_seq(None).map_err(io::Error::from)?;
    let mut consumed = 0;
    image.visit_sections(None, |header, records| {
        // CSV's scan tolerates skipped bytes. A structured export must flag
        // gaps instead of presenting a partial archive as complete.
        if image.survey[consumed..].as_ptr() != header.as_ptr() || records.is_empty() {
            return Err(invalid("unrecognized data or empty section in survey"));
        }
        consumed += SECTION_BYTES + records.len();
        let month = Month::try_from(header[5])
            .map_err(|_| invalid("invalid recorded section date or time"))?;
        let date = Date::from_calendar_date(2000 + i32::from(header[4]), month, header[6])
            .ok()
            .and_then(|date| date.with_hms(header[7], header[8], 0).ok())
            .ok_or_else(|| invalid("invalid recorded section date or time"))?;
        let direction = match header[12] {
            0 => "IN",
            1 => "OUT",
            _ => return Err(invalid("invalid section direction")),
        };
        sections
            .serialize_element(&Section {
                date: format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}",
                    date.year(),
                    u8::from(date.month()),
                    date.day(),
                    date.hour(),
                    date.minute()
                ),
                direction,
                name: header[9..12].iter().copied().map(char::from).collect(),
                shots: Shots(records),
                version: 5,
            })
            .map_err(io::Error::from)
    })?;
    if consumed != image.survey.len() {
        return Err(invalid("unrecognized trailing data in survey").into());
    }
    sections.end().map_err(io::Error::from)?;
    output.write_all(b"\n")?;
    Ok(())
}
