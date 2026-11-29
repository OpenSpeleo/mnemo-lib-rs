//! File actions used by the mnemo CLI.
use crate::{DmpError, DmpFile};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};
use time::Date;

/// Parse the Python CLI's signed floating-point depth offset in metres.
pub fn parse_depth_offset(s: &str) -> Result<f64, DmpError> {
    crate::numeric::decimal(s)
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| crate::invalid("Expected a number"))
}

/// Parse a strictly positive post-survey length multiplier.
pub fn parse_length_scaling(s: &str) -> Result<f64, DmpError> {
    let value = parse_depth_offset(s)?;
    if value > 0.0 {
        Ok(value)
    } else {
        Err(crate::invalid("Length scaling must be positive"))
    }
}

/// Parse an integral compass offset in degrees.
pub fn parse_compass_offset(s: &str) -> Result<u16, DmpError> {
    crate::numeric::decimal(s)
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| (0..360).contains(v))
        .map(|v| v as u16)
        .ok_or_else(|| crate::invalid("Expected a compass offset in 0..360"))
}

/// Post-survey edits, applied to every shot including the EOS record.
#[derive(Default, Debug, Clone)]
pub struct Corrections {
    pub date: Option<Date>,
    pub length_scaling: Option<f64>,
    pub compass_offset: Option<u16>,
    pub depth_offset: Option<f64>,
    pub reverse_azimuth: bool,
}

impl Corrections {
    pub fn apply(&self, file: &mut DmpFile) -> Result<(), DmpError> {
        if self.length_scaling.is_some_and(|v| v.is_nan() || v <= 0.0) {
            return Err(crate::invalid("Length scaling must be positive"));
        }
        if self.compass_offset.is_some_and(|v| v >= 360) {
            return Err(crate::invalid("Compass offset must be in 0..360"));
        }
        for section in &mut file.sections {
            if let Some(date) = self.date {
                section.date = date.with_time(section.date.time());
            }
            for shot in &mut section.shots {
                if let Some(scale) = self.length_scaling {
                    shot.length = decimal_round(shot.length * scale, 2);
                }
                if let Some(offset) = self.compass_offset {
                    shot.head_in =
                        decimal_round((shot.head_in + f64::from(offset)).rem_euclid(360.0), 1);
                    shot.head_out =
                        decimal_round((shot.head_out + f64::from(offset)).rem_euclid(360.0), 1);
                }
                if let Some(offset) = self.depth_offset {
                    shot.depth_in = decimal_round(shot.depth_in + offset, 2);
                    shot.depth_out = decimal_round(shot.depth_out + offset, 2);
                }
                if self.reverse_azimuth {
                    shot.head_in = (shot.head_in + 180.0).rem_euclid(360.0).round_ties_even();
                    shot.head_out = (shot.head_out + 180.0).rem_euclid(360.0).round_ties_even();
                }
            }
        }
        Ok(())
    }
}

// Decimal formatting rounds the original binary64 value, as Python round(x, digits) does.
fn decimal_round(value: f64, digits: usize) -> f64 {
    format!("{value:.digits$}").parse().expect("formatted f64")
}

fn write(path: &Path, contents: &str, overwrite: bool) -> Result<(), DmpError> {
    let file = fs::OpenOptions::new()
        .write(true)
        .create(overwrite)
        .create_new(!overwrite)
        .truncate(overwrite)
        .open(path);
    let mut file =
        file.map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    Ok(file.write_all(contents.as_bytes())?)
}

fn load(input: &Path, output: &Path, overwrite: bool) -> Result<DmpFile, DmpError> {
    fs::metadata(input)?;
    if !overwrite && output.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists; use --overwrite", output.display()),
        )
        .into());
    }
    DmpFile::from_dmp(input)
}

pub fn convert(input: &Path, output: &Path, overwrite: bool) -> Result<(), DmpError> {
    write(
        output,
        &load(input, output, overwrite)?.to_json()?,
        overwrite,
    )
}

pub fn correct(
    input: &Path,
    output: &Path,
    changes: &Corrections,
    overwrite: bool,
) -> Result<(), DmpError> {
    let mut file = load(input, output, overwrite)?;
    changes.apply(&mut file)?;
    write(output, &file.to_dmp()?, overwrite)
}

pub fn split(input: &Path, directory: &Path, overwrite: bool) -> Result<(), DmpError> {
    fs::metadata(input)?;
    let mut entries = fs::read_dir(directory)?;
    if !overwrite && entries.next().transpose()?.is_some() {
        return Err(crate::invalid(format!(
            "{} is not empty; use --overwrite",
            directory.display()
        )));
    }
    let name = input
        .file_name()
        .ok_or_else(|| crate::invalid("Input has no filename"))?;
    let file = DmpFile::from_dmp(input)?;
    for (index, section) in file.sections.into_iter().enumerate() {
        let mut filename = name.to_os_string();
        filename.push(format!(".{}.dmp", index + 1));
        let output = DmpFile {
            sections: vec![section],
        };
        write(&directory.join(filename), &output.to_dmp()?, overwrite)?;
    }
    Ok(())
}
