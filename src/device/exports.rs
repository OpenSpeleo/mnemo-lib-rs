//! Device export bodies from an immutable logical EEPROM snapshot.
//!
//! No persistent mutation or I/O to a device occurs here. The original layouts
//! are documented in survey-storage.md and dmp-compatibility.md in the
//! reference. Native CSV uses raw section-name bytes, including non-UTF-8 data.

mod json;

use std::fmt;
use std::io;
use std::io::Write;

pub use super::records::{EEPROM_BYTES, SURVEY_START};
use super::records::{END_POINTER_OFFSET as END_POINTER, USB_TRAILER};
const SECTION_MAGIC: &[u8] = b"\x05DYe";
const SHOT_MAGIC: &[u8] = b"9CM";
const SECTION_BYTES: usize = 13;
const SHOT_BYTES: usize = 35;
const CSV_HEADER: &str = "Section Name,TypeShot,Length(m),Depth IN(m),Depth OUT(m),Heading IN(dd),Heading OUT(dd),Pitch IN(dd),Pitch OUT(dd),Left(m),Right(m),Up(m),Down(m),Temperature(°C),Time,Marker\n";

#[derive(Clone, Copy, Debug)]
pub enum ExportFormat {
    Usb,
    HttpDmp,
    Json,
    Csv { first_shot: Option<u16> },
}

#[derive(Debug)]
pub enum ExportError {
    WrongImageSize(usize),
    InvalidEnd(u16),
    TruncatedSection(usize),
    DamagedShot(usize),
    MissingSection(u16),
    Output(io::Error),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongImageSize(n) => {
                write!(f, "expected {EEPROM_BYTES} logical EEPROM bytes, got {n}")
            }
            Self::InvalidEnd(end) => write!(f, "survey end {end} precedes address {SURVEY_START}"),
            Self::TruncatedSection(at) => {
                write!(f, "incomplete section header at EEPROM address {at}")
            }
            Self::DamagedShot(at) => write!(f, "incomplete or damaged shot at EEPROM address {at}"),
            Self::MissingSection(at) => {
                write!(f, "no section has its first shot at EEPROM address {at}")
            }
            Self::Output(error) => write!(f, "export output failed: {error}"),
        }
    }
}

impl std::error::Error for ExportError {}

impl From<io::Error> for ExportError {
    fn from(error: io::Error) -> Self {
        Self::Output(error)
    }
}

pub struct NativeImage<'a> {
    survey: &'a [u8],
}

impl<'a> NativeImage<'a> {
    pub fn new(image: &'a [u8]) -> Result<Self, ExportError> {
        if image.len() != EEPROM_BYTES {
            return Err(ExportError::WrongImageSize(image.len()));
        }
        let end = u16::from_be_bytes([image[END_POINTER], image[END_POINTER + 1]]);
        if usize::from(end) < SURVEY_START {
            return Err(ExportError::InvalidEnd(end));
        }
        Ok(Self {
            survey: &image[SURVEY_START..usize::from(end)],
        })
    }

    pub fn write_to(
        &self,
        format: ExportFormat,
        mut output: impl Write,
    ) -> Result<(), ExportError> {
        match format {
            ExportFormat::Usb => {
                output.write_all(self.survey)?;
                output.write_all(USB_TRAILER)?;
            }
            ExportFormat::HttpDmp => {
                for &byte in self.survey {
                    write!(output, "{};", byte as i8)?;
                }
            }
            ExportFormat::Json => json::write(self, &mut output)?,
            ExportFormat::Csv { first_shot } => {
                // Check selected source ranges before the first outward byte.
                // The second pass borrows the same immutable snapshot.
                self.visit_sections(first_shot, |_, _| Ok(()))?;
                self.visit_sections(first_shot, |header, records| {
                    output.write_all(CSV_HEADER.as_bytes())?;
                    for shot in records.as_chunks::<SHOT_BYTES>().0.iter() {
                        write_shot(&mut output, header, shot)?;
                    }
                    output.write_all(b"\n\n")
                })?;
            }
        }
        Ok(())
    }

    fn visit_sections(
        &self,
        first_shot: Option<u16>,
        mut visit: impl FnMut(&[u8], &[u8]) -> io::Result<()>,
    ) -> Result<(), ExportError> {
        // The empty-memory CSV response precedes item selection in the original.
        if self.survey.is_empty() {
            return Ok(());
        }
        let mut cursor = 0;
        while cursor < self.survey.len() {
            let remaining = &self.survey[cursor..];
            if remaining.len() < SECTION_MAGIC.len() && SECTION_MAGIC.starts_with(remaining) {
                return Err(ExportError::TruncatedSection(SURVEY_START + cursor));
            }
            if !remaining.starts_with(SECTION_MAGIC) {
                cursor += 1;
                continue;
            }
            let header = remaining
                .get(..SECTION_BYTES)
                .ok_or(ExportError::TruncatedSection(SURVEY_START + cursor))?;
            cursor += SECTION_BYTES;
            let start = cursor;
            while cursor < self.survey.len() {
                let tail = &self.survey[cursor..];
                if tail.len() < SHOT_MAGIC.len() && SHOT_MAGIC.starts_with(tail) {
                    return Err(ExportError::DamagedShot(SURVEY_START + cursor));
                }
                if !tail.starts_with(SHOT_MAGIC) {
                    break;
                }
                let shot = tail
                    .get(..SHOT_BYTES)
                    .filter(|record| record[32..] == [0x5f, 0x19, 0x23])
                    .ok_or(ExportError::DamagedShot(SURVEY_START + cursor))?;
                cursor += SHOT_BYTES;
                if shot[3] > 2 {
                    break;
                }
            }
            if first_shot.is_none_or(|at| usize::from(at) == SURVEY_START + start) {
                visit(header, &self.survey[start..cursor])?;
                if first_shot.is_some() {
                    return Ok(());
                }
            }
        }
        match first_shot {
            Some(at) => Err(ExportError::MissingSection(at)),
            None => Ok(()),
        }
    }
}

fn write_shot(out: &mut impl Write, header: &[u8], shot: &[u8]) -> io::Result<()> {
    let name = &header[9..12];
    let name_length = name
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(name.len());
    out.write_all(&name[..name_length])?;
    let kind = ["CSA", "CSB", "STD", "EOC"][usize::from(shot[3].min(3))];
    let unsigned = |at: usize| f64::from(u16::from_be_bytes([shot[at], shot[at + 1]]));
    let signed = |at: usize| f64::from(i16::from_be_bytes([shot[at], shot[at + 1]]));
    write!(
        out,
        ",{kind},{:.2},{:.2},{:.2}",
        unsigned(8) / 100.0,
        signed(10) / 100.0,
        signed(12) / 100.0
    )?;
    write!(
        out,
        ",{:.1},{:.1},{:.1},{:.1}",
        unsigned(4) / 10.0,
        unsigned(6) / 10.0,
        signed(14) / 10.0,
        signed(16) / 10.0
    )?;
    for offset in [18, 20, 22, 24] {
        write!(out, ",{:.1}", unsigned(offset) / 100.0)?;
    }
    writeln!(
        out,
        ",{:.1},{:02}/{:02}/{:02} - {:02}:{:02}:{:02},{}",
        signed(26) / 10.0,
        header[4],
        header[5],
        header[6],
        shot[28],
        shot[29],
        shot[30],
        shot[31]
    )
}
