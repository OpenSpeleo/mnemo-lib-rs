//! Data supplied by the acquisition adapter after an actual measurement.
//! Units already match the native record. Validity and age are explicit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub heading_tenths: u16,
    pub pitch_tenths: i16,
    pub depth_cm: i16,
    pub temperature_tenths: i16,
    pub measured_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleError {
    Unavailable,
    FutureSample,
    Stale,
    InvalidHeading,
    InvalidPitch,
}

impl Endpoint {
    pub fn fresh(self, now_ms: u64, oldest_ms: u64) -> Result<Self, SampleError> {
        if self.measured_at_ms > now_ms {
            return Err(SampleError::FutureSample);
        }
        if self.measured_at_ms < oldest_ms {
            return Err(SampleError::Stale);
        }
        if self.heading_tenths > 3600 {
            return Err(SampleError::InvalidHeading);
        }
        if !(-900..=900).contains(&self.pitch_tenths) {
            return Err(SampleError::InvalidPitch);
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Measured(Endpoint),
    DepthOnly { depth_cm: i16, measured_at_ms: u64 },
}

impl Entry {
    fn fields(self) -> (u16, i16, i16) {
        match self {
            Self::Measured(point) => (point.heading_tenths, point.pitch_tenths, point.depth_cm),
            Self::DepthOnly { depth_cm, .. } => (9999, 9999, depth_cm),
        }
    }
}

/// Warnings recorded for the last committed directed shot. The heading label
/// truncates tenths. A result can set both warnings independently.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShotWarnings {
    pub heading_degrees: Option<u16>,
    pub depth_exceeds_length: bool,
}

impl ShotWarnings {
    pub fn any(self) -> bool {
        self.heading_degrees.is_some() || self.depth_exceeds_length
    }
}

/// The portion of a confirmed 35-byte shot needed by the survey display.
/// The archive owner checks the whole image and record framing before undo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommittedReading {
    pub marker: u8,
    pub warnings: ShotWarnings,
}

impl CommittedReading {
    pub fn from_record(record: &[u8; 35]) -> Self {
        let word = |at: usize| u16::from_be_bytes([record[at], record[at + 1]]);
        let inside = i32::from(word(4));
        let outside = i32::from(word(6));
        // Native 0x10027a0c only wraps when the endpoints cross these two
        // strict quadrants. Other deltas may legitimately exceed 180 degrees.
        let difference = if outside < 900 && inside > 2700 {
            outside - i32::from((inside - 3600) as i16)
        } else if inside < 900 && outside > 2700 {
            inside - i32::from((outside - 3600) as i16)
        } else {
            i32::from(inside as i16) - outside
        };
        // The original helper uses the sign of the full subtraction and
        // narrows its absolute magnitude to a signed halfword before comparing.
        let magnitude = difference.unsigned_abs() as i16;
        let entry_depth = i32::from(word(10) as i16);
        let exit_depth = i32::from(word(12) as i16);
        Self {
            marker: record[31],
            warnings: ShotWarnings {
                heading_degrees: (magnitude > 50).then_some((magnitude as u16) / 10),
                depth_exceeds_length: entry_depth.abs_diff(exit_depth) > u32::from(word(8)),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    pub entry: Entry,
    pub exit: Endpoint,
    pub length_cm: u16,
    pub lrud_cm: [u16; 4],
    pub time: [u8; 3],
    pub marker: u8,
    pub reversed: bool,
}

impl Shot {
    /// The native EEPROM writer emits big-endian pairs and two's complement
    /// depths/angles. One-Go suppresses only the entry angle fields.
    pub fn record(self) -> [u8; 35] {
        let mut record = [0; 35];
        record[..4].copy_from_slice(b"9CM\x02");
        let (entry_heading, entry_pitch, entry_depth) = self.entry.fields();
        // The native exit helper applies direction to both working headings,
        // including a suppressed One-Go heading. Pitch retains its sentinel.
        let directed = |angle| {
            if self.reversed {
                (angle + 1800u16) % 3600
            } else {
                angle
            }
        };
        let words = [
            directed(entry_heading),
            directed(self.exit.heading_tenths),
            self.length_cm,
            entry_depth as u16,
            self.exit.depth_cm as u16,
            entry_pitch as u16,
            self.exit.pitch_tenths as u16,
            self.lrud_cm[0],
            self.lrud_cm[1],
            self.lrud_cm[2],
            self.lrud_cm[3],
            self.exit.temperature_tenths as u16,
        ];
        for (bytes, value) in record[4..28].as_chunks_mut::<2>().0.iter_mut().zip(words) {
            bytes.copy_from_slice(&value.to_be_bytes());
        }
        record[28..31].copy_from_slice(&self.time);
        record[31] = self.marker;
        record[32..].copy_from_slice(b"_\x19#");
        record
    }
}

pub fn end_record() -> [u8; 35] {
    super::records::end_record()
}

#[cfg(test)]
mod warning_limits {
    use super::*;
    fn warnings(
        inside: u16,
        outside: u16,
        depth_in: i16,
        depth_out: i16,
        length: u16,
    ) -> ShotWarnings {
        let mut bytes = end_record();
        bytes[3] = 2;
        for (at, value) in [
            (4, inside),
            (6, outside),
            (8, length),
            (10, depth_in as u16),
            (12, depth_out as u16),
        ] {
            bytes[at..at + 2].copy_from_slice(&value.to_be_bytes());
        }
        CommittedReading::from_record(&bytes).warnings
    }

    #[test]
    fn strict_quadrants_five_degrees_truncation_and_one_go() {
        for (inside, outside, degrees) in [
            (45, 3595, None),
            (46, 3595, Some(5)),
            (3595, 46, Some(5)),
            (2700, 0, Some(270)),
            (2701, 0, Some(89)),
            (900, 3599, Some(269)),
            (899, 3599, Some(90)),
            (3550, 50, Some(10)),
            (0, 3600, None),
            (9999, 50, Some(634)),
            (9999, 1800, Some(819)),
        ] {
            assert_eq!(warnings(inside, outside, 0, 0, 0).heading_degrees, degrees);
        }
    }

    #[test]
    fn signed_endpoint_depths_are_widened_before_absolute_distance() {
        assert!(!warnings(0, 0, i16::MIN, i16::MAX, u16::MAX).depth_exceeds_length);
        assert!(warnings(0, 0, i16::MAX, i16::MIN, u16::MAX - 1).depth_exceeds_length);
        assert!(warnings(0, 0, -1, 0, 0).depth_exceeds_length);
        assert!(!warnings(0, 0, -120, -120, 0).any());
    }
}
