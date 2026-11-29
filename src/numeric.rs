//! Numeric input rules at the JSON and text boundaries.
use serde::{Deserialize, Deserializer, de::Error};
use serde_json::Value;
use std::borrow::Cow;

/// Normalize decimal digits and separators accepted by Python's int/float.
/// The common ASCII representation borrows the input.
pub(crate) fn decimal(input: &str) -> Option<Cow<'_, str>> {
    let input = input.trim();
    if input.is_ascii() && !input.contains('_') {
        return Some(Cow::Borrowed(input));
    }
    let mut normalized = String::with_capacity(input.len());
    let mut characters = input.chars().peekable();
    let mut previous_digit = false;
    while let Some(c) = characters.next() {
        if c == '_' {
            if !previous_digit || characters.peek().copied().and_then(decimal_digit).is_none() {
                return None;
            }
            previous_digit = false;
        } else if let Some(digit) = decimal_digit(c) {
            normalized.push(char::from(b'0' + digit));
            previous_digit = true;
        } else {
            normalized.push(c);
            previous_digit = false;
        }
    }
    Some(Cow::Owned(normalized))
}

fn decimal_digit(c: char) -> Option<u8> {
    let n = u32::from(c);
    let i = DECIMAL_ZEROS.partition_point(|&zero| zero <= n);
    let digit = n - DECIMAL_ZEROS.get(i.checked_sub(1)?)?;
    (digit < 10).then_some(digit as u8)
}

fn as_float(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::String(s) => decimal(s)?.parse().ok(),
        _ => None,
    }
}

fn as_integer(value: &Value) -> Option<i64> {
    match value {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) if n.is_i64() => n.as_i64(),
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64()?;
            (f.fract() == 0.0 && (-2.0_f64.powi(63)..2.0_f64.powi(63)).contains(&f))
                .then_some(f as i64)
        }
        Value::String(s) => {
            let s = decimal(s)?;
            let whole = match s.split_once('.') {
                Some((whole, tail)) if !tail.is_empty() && tail.bytes().all(|b| b == b'0') => whole,
                _ => &s,
            };
            whole.parse().ok()
        }
        _ => None,
    }
}

pub(crate) fn integer<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    as_integer(&Value::deserialize(d)?).ok_or_else(|| D::Error::custom("Expected an integer"))
}

pub(crate) fn float<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    as_float(&Value::deserialize(d)?).ok_or_else(|| D::Error::custom("Expected a number"))
}

pub(crate) fn nonnegative_numeric<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    as_float(&Value::deserialize(d)?)
        .map(|v| v.max(0.0))
        .ok_or_else(|| D::Error::custom("Expected numeric or empty value"))
}

pub(crate) fn optional_float<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Option::<Value>::deserialize(d)?
        .map(|v| as_float(&v).ok_or_else(|| D::Error::custom("Expected a number")))
        .transpose()
}

pub(crate) fn optional_byte<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u8>, D::Error> {
    Option::<Value>::deserialize(d)?
        .map(|v| {
            as_integer(&v)
                .and_then(|n| n.try_into().ok())
                .ok_or_else(|| D::Error::custom("Expected a byte"))
        })
        .transpose()
}

// Decimal zero code points from Unicode 16.0.0 (unicodedata.decimal).
const DECIMAL_ZEROS: &[u32] = &[
    48, 1632, 1776, 1984, 2406, 2534, 2662, 2790, 2918, 3046, 3174, 3302, 3430, 3558, 3664, 3792,
    3872, 4160, 4240, 6112, 6160, 6470, 6608, 6784, 6800, 6992, 7088, 7232, 7248, 42528, 43216,
    43264, 43472, 43504, 43600, 44016, 65296, 66720, 68912, 68928, 69734, 69872, 69942, 70096,
    70384, 70736, 70864, 71248, 71360, 71376, 71386, 71472, 71904, 72016, 72688, 72784, 73040,
    73120, 73552, 90416, 92768, 92864, 93008, 93552, 118000, 120782, 120792, 120802, 120812,
    120822, 123200, 123632, 124144, 124401, 125264, 130032,
];
