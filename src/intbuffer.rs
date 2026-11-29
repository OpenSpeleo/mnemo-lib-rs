use crate::DmpError;
use std::borrow::Cow;

/// Immutable token storage with Python-compatible cursor/bounds operations.
#[derive(Debug, Clone)]
pub struct IntegerBuffer<'a> {
    buffer: Cow<'a, [i64]>,
    pub cursor: usize,
}
impl<'a> IntegerBuffer<'a> {
    pub fn new(buffer: Vec<i64>) -> Self {
        Self {
            buffer: Cow::Owned(buffer),
            cursor: 0,
        }
    }

    pub fn borrowed(buffer: &'a [i64]) -> Self {
        Self {
            buffer: Cow::Borrowed(buffer),
            cursor: 0,
        }
    }
    /// Dynamic-input boundary used to preserve upstream type-validation tests.
    pub fn from_json(value: &serde_json::Value) -> Result<Self, DmpError> {
        let values = value
            .as_array()
            .ok_or_else(|| DmpError::InvalidData("Buffer must be a list of integers".into()))?;
        let tokens = values
            .iter()
            .map(|v| {
                v.as_i64()
                    .or_else(|| v.as_bool().map(i64::from))
                    .ok_or_else(|| {
                        DmpError::InvalidData("Buffer must be a list of integers".into())
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self::new(tokens))
    }
    pub fn read_one(&mut self) -> Result<i64, DmpError> {
        let index = self.cursor;
        // The reference advances even if a single-item read fails.
        self.cursor = self.cursor.saturating_add(1);
        self.buffer.get(index).copied().ok_or(DmpError::Bounds)
    }
    pub fn read(&mut self, count: isize) -> Result<Vec<i64>, DmpError> {
        Ok(self.read_slice(count)?.to_vec())
    }
    pub(crate) fn read_slice(&mut self, count: isize) -> Result<&[i64], DmpError> {
        if count <= 0 {
            return Err(DmpError::InvalidCount);
        }
        let end = self
            .cursor
            .checked_add(count as usize)
            .ok_or(DmpError::Bounds)?;
        let values = self.buffer.get(self.cursor..end).ok_or(DmpError::Bounds)?;
        self.cursor = end;
        Ok(values)
    }
    pub fn peek(&self, count: isize) -> Result<Vec<i64>, DmpError> {
        if count <= 0 {
            return Err(DmpError::Bounds);
        }
        let end = self
            .cursor
            .checked_add(count as usize)
            .ok_or(DmpError::Bounds)?;
        self.buffer
            .get(self.cursor..end)
            .map(|s| s.to_vec())
            .ok_or(DmpError::Bounds)
    }
    pub fn read_int16_be(&mut self) -> Result<i64, DmpError> {
        let high = self.read_one()?;
        let low = self.read_one()?;
        high.checked_mul(256)
            .and_then(|v| v.checked_add(low & 0xff))
            .ok_or_else(|| DmpError::InvalidData("Integer overflow".into()))
    }
    pub fn seek(&mut self, index: isize) -> Result<(), DmpError> {
        if index < 0 || index as usize >= self.buffer.len() {
            return Err(DmpError::Bounds);
        }
        self.cursor = index as usize;
        Ok(())
    }
    pub fn get(&self, index: isize) -> Result<i64, DmpError> {
        let resolved = if index < 0 {
            self.buffer.len() as isize + index
        } else {
            index
        };
        if resolved < 0 {
            return Err(DmpError::Bounds);
        }
        self.buffer
            .get(resolved as usize)
            .copied()
            .ok_or(DmpError::Bounds)
    }
    pub fn reset(&mut self) {
        self.cursor = 0;
    }
    pub fn len(&self) -> usize {
        self.buffer.len()
    }
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }
    pub fn remaining(&self) -> usize {
        self.buffer.len().saturating_sub(self.cursor)
    }
}

impl<'a> IntoIterator for &'a IntegerBuffer<'_> {
    type Item = &'a i64;
    type IntoIter = std::slice::Iter<'a, i64>;
    fn into_iter(self) -> Self::IntoIter {
        self.buffer.iter()
    }
}
