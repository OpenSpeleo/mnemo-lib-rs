//! Semicolon-delimited decimal tokens and version-specific section framing.
use crate::{DmpError, invalid};

/// Split damaged v5 files at each section header, retaining the final segment.
pub fn try_split_dmp_in_sections(tokens: &[i64]) -> Result<Vec<&[i64]>, DmpError> {
    match tokens.first() {
        Some(5) => (),
        Some(2) => return Err(DmpError::RepairUnavailable),
        Some(v) => return Err(DmpError::UnsupportedVersion(*v)),
        None => return Err(invalid("Empty DMP input")),
    }
    let mut sections = Vec::new();
    let mut start = 0;
    for (i, header) in tokens.windows(4).enumerate().skip(1) {
        if header == [5, 68, 89, 101] {
            sections.push(&tokens[start..i]);
            start = i;
        }
    }
    sections.push(&tokens[start..]);
    Ok(sections)
}

pub fn parse_tokens(text: &str) -> Result<Vec<i64>, DmpError> {
    text.trim()
        .split(';')
        .filter(|s| !s.is_empty())
        .map(|s| {
            crate::numeric::decimal(s)
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| invalid(format!("Invalid DMP integer token: {s:?}")))
        })
        .collect()
}

pub fn split_sections(tokens: &[i64]) -> Result<Vec<&[i64]>, DmpError> {
    let version = *tokens.first().ok_or_else(|| invalid("Empty DMP input"))?;
    let patterns = match version {
        2 => {
            let mut p = vec![0; 16];
            p[0] = 3;
            vec![p]
        }
        5 => {
            let mut p = vec![57, 67, 77, 3];
            p.extend([0; 28]);
            p.extend([95, 25, 35]);
            let mut buggy = p.clone();
            buggy[4..8].copy_from_slice(&[7, 8, 7, 8]);
            vec![p, buggy]
        }
        _ => return Err(DmpError::UnsupportedVersion(version)),
    };
    let mut sections = Vec::new();
    let mut start = 0;
    for (i, window) in tokens.windows(patterns[0].len()).enumerate() {
        if patterns.iter().any(|p| p == window) {
            let end = i + window.len();
            sections.push(&tokens[start..end]);
            start = end;
        }
    }
    Ok(sections)
}

/// Python reference encoding, including its negative high-token division by 255.
/// This deliberately is not conventional signed-i16 serialization.
pub fn encode_int16_be(value: f64) -> Result<[i64; 2], DmpError> {
    let n = value.round_ties_even();
    if !n.is_finite() || !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&n) {
        return Err(invalid("DMP numeric value cannot be encoded"));
    }
    let n = n as i64;
    let high = if n >= 0 {
        (n >> 8) & 0xff
    } else {
        n.div_euclid(255)
    };
    let low = n & 0xff;
    Ok([high, if low >= 128 { low - 256 } else { low }])
}
