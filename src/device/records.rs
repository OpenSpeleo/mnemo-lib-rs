//! Bounded native v5 section/shot framing and field encoding.
//! These borrowed/fixed-size APIs do not allocate a whole DMP object.
pub const EEPROM_BYTES: usize = 65_536;
pub const SURVEY_START: usize = 800;
pub const HEADER_LEN: usize = 13;
pub const RECORD_LEN: usize = 35;
pub const HEADER_PREFIX_LEN: usize = 9;
pub const LRUD_OFFSET: u16 = 18;
pub const MARKER_OFFSET: u16 = 31;
pub const END_POINTER_OFFSET: usize = 0x32;
pub const COUNTER_OFFSET: usize = 0x31;
pub const MARKER_ALLOCATOR_OFFSET: usize = 0x35;
pub const USB_TRAILER: &[u8; 7] = b"MN2Over";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SectionIndex {
    pub date: [u8; 5],
    pub name: [u8; 3],
    pub direction: u8,
    pub first_shot: u16,
    pub shot_count: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Header<'a>(&'a [u8; HEADER_LEN]);
impl<'a> Header<'a> {
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        let raw: &[u8; HEADER_LEN] = bytes.try_into().ok()?;
        raw.starts_with(b"\x05DYe").then_some(Self(raw))
    }
    pub fn date(self) -> [u8; 5] {
        self.0[4..9].try_into().unwrap()
    }
    pub fn name(self) -> [u8; 3] {
        self.0[9..12].try_into().unwrap()
    }
    pub fn direction(self) -> u8 {
        self.0[12]
    }
}
pub fn encode_header(
    date: [u8; 5],
    name: [u8; 3],
    direction: u8,
) -> Result<[u8; HEADER_LEN], &'static str> {
    if direction > 1 {
        return Err("invalid survey direction");
    }
    let mut header = [0; HEADER_LEN];
    header[..4].copy_from_slice(b"\x05DYe");
    header[4..9].copy_from_slice(&date);
    header[9..12].copy_from_slice(&name);
    header[12] = direction;
    Ok(header)
}
#[derive(Clone, Copy, Debug)]
pub struct Record<'a>(&'a [u8; RECORD_LEN]);
impl<'a> Record<'a> {
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        let raw: &[u8; RECORD_LEN] = bytes.try_into().ok()?;
        (raw.starts_with(b"9CM") && &raw[32..] == b"_\x19#").then_some(Self(raw))
    }
    pub fn kind(self) -> u8 {
        self.0[3]
    }
    pub fn marker(self) -> u8 {
        self.0[31]
    }
    pub fn dimensions(self) -> [u16; 4] {
        std::array::from_fn(|i| u16::from_be_bytes([self.0[18 + 2 * i], self.0[19 + 2 * i]]))
    }
}
pub fn valid_header(bytes: &[u8]) -> bool {
    Header::parse(bytes).is_some_and(|header| header.direction() <= 1)
}
pub fn live_record(bytes: &[u8]) -> bool {
    Record::parse(bytes).is_some_and(|record| record.kind() == 2)
}
pub fn append_or_close_record(bytes: &[u8]) -> bool {
    Record::parse(bytes).is_some_and(|record| matches!(record.kind(), 2 | 3))
}
pub fn end_record() -> [u8; RECORD_LEN] {
    let mut record = [0; RECORD_LEN];
    record[..4].copy_from_slice(b"9CM\x03");
    record[32..].copy_from_slice(b"_\x19#");
    record
}
pub fn dimensions_patch(values: [u16; 4]) -> [u8; 8] {
    let mut bytes = [0; 8];
    for (i, value) in values.into_iter().enumerate() {
        bytes[2 * i..2 * i + 2].copy_from_slice(&value.to_be_bytes());
    }
    bytes
}
pub fn marker_patch(value: u8) -> [u8; 1] {
    [value]
}
pub fn image_end(image: &[u8]) -> Option<u16> {
    Some(u16::from_be_bytes(
        image
            .get(END_POINTER_OFFSET..END_POINTER_OFFSET + 2)?
            .try_into()
            .ok()?,
    ))
}
pub fn image_counter(image: &[u8]) -> Option<u8> {
    image.get(COUNTER_OFFSET).copied()
}
pub fn image_allocator(image: &[u8]) -> Option<u8> {
    image.get(MARKER_ALLOCATOR_OFFSET).copied()
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IndexError {
    ImageLength,
    EndBeforeSurvey,
}

pub fn index_end(image: &[u8]) -> Result<usize, IndexError> {
    if image.len() != EEPROM_BYTES {
        return Err(IndexError::ImageLength);
    }
    let end = usize::from(image_end(image).unwrap());
    if end < SURVEY_START {
        return Err(IndexError::EndBeforeSurvey);
    }
    Ok(end)
}
pub fn encode_end_pointer(end: u16) -> [u8; 2] {
    end.to_be_bytes()
}
pub fn scan_index<const N: usize>(
    image: &[u8],
    completed: &mut dyn FnMut(usize),
) -> Result<([SectionIndex; N], usize), IndexError> {
    let end = index_end(image)?;
    let mut rows = [SectionIndex::default(); N];
    let mut count = 0;
    let mut cursor = SURVEY_START;
    while cursor + 13 <= end && count < rows.len() {
        if !image[cursor..].starts_with(b"\x05DYe") {
            cursor += 1;
            completed(cursor - SURVEY_START);
            continue;
        }
        let header = &image[cursor..cursor + 13];
        let first = cursor + 13;
        let mut records = 0u8;
        cursor = first;
        while cursor + 35 <= end {
            let shot = &image[cursor..cursor + 35];
            if !shot.starts_with(b"9CM") || &shot[32..] != b"_\x19#" {
                records = 0;
                break;
            }
            cursor += 35;
            completed(cursor - SURVEY_START);
            if shot[3] > 2 {
                break;
            }
            records = records.wrapping_add(1);
        }
        if records != 0 {
            rows[count] = SectionIndex {
                date: header[4..9].try_into().unwrap(),
                name: header[9..12].try_into().unwrap(),
                direction: header[12],
                first_shot: first as u16,
                shot_count: records,
            };
            count += 1;
        }
        // The completed position never regresses on a corrupt shot.
        if cursor == first {
            completed(first - SURVEY_START);
        }
    }
    Ok((rows, count))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BootTail {
    Complete,
    AppendEnd,
    NeedsService,
}

/// Native 3.4.3 startup decision (0x10017e04). A false result means no
/// append was requested; it says nothing about earlier records or the footer.
pub fn boot_repair<E>(
    end: u16,
    mut read_byte: impl FnMut(u16) -> Result<u8, E>,
) -> Result<bool, E> {
    if !(835..=65500).contains(&end) {
        return Ok(false);
    }
    for (i, expected) in [0x39, 0x43, 0x4d, 3].into_iter().enumerate() {
        if read_byte(end - 35 + i as u16)? != expected {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Full structural inspection for archive consumers that require a framed survey.
pub fn boot_tail(image: &[u8]) -> BootTail {
    framed_tail(image, false)
}
pub fn framed_tail(image: &[u8], known_direction: bool) -> BootTail {
    inspect_framed_tail(image, known_direction, |_| {})
}

pub fn inspect_framed_tail(
    image: &[u8],
    known_direction: bool,
    nonempty: impl FnMut([u8; 3]),
) -> BootTail {
    if image.len() != EEPROM_BYTES {
        return BootTail::NeedsService;
    }
    let end = usize::from(u16::from_be_bytes([image[0x32], image[0x33]]));
    let Some(records) = image.get(SURVEY_START..end) else {
        return BootTail::NeedsService;
    };
    inspect_records(records, known_direction, nonempty)
}

pub fn inspect_records(
    image: &[u8],
    known_direction: bool,
    mut nonempty: impl FnMut([u8; 3]),
) -> BootTail {
    let end = image.len();
    if end == 0 {
        return BootTail::Complete;
    }
    if end < 13 {
        return BootTail::NeedsService;
    }
    let mut cursor = 0;
    while cursor < end {
        if cursor + 13 > end || &image[cursor..cursor + 4] != b"\x05DYe" {
            return BootTail::NeedsService;
        }
        if known_direction && image[cursor + 12] > 1 {
            return BootTail::NeedsService;
        }
        let name = [image[cursor + 9], image[cursor + 10], image[cursor + 11]];
        cursor += 13;
        let records_at = cursor;
        loop {
            if cursor == end {
                return if cursor > records_at && (835..=65500).contains(&(SURVEY_START + end)) {
                    BootTail::AppendEnd
                } else {
                    BootTail::NeedsService
                };
            }
            if cursor + 35 > end {
                return BootTail::NeedsService;
            }
            let bytes = &image[cursor..cursor + 35];
            if !bytes.starts_with(b"9CM") || &bytes[32..] != b"_\x19#" || bytes[3] > 3 {
                return BootTail::NeedsService;
            }
            cursor += 35;
            if bytes[3] == 3 {
                if cursor - records_at > 35 {
                    nonempty(name);
                }
                break;
            }
        }
    }
    BootTail::Complete
}

/// Framing observation only; the application binds this to its own immutable
/// native preimages and mutation authority before issuing any storage effect.
pub struct ActiveRecords {
    pub end: u16,
    pub header_at: u16,
    pub header: [u8; HEADER_LEN],
    pub last: Option<[u8; RECORD_LEN]>,
    pub previous: Option<[u8; RECORD_LEN]>,
    pub raw_allocator: u8,
}
pub fn active_tail(
    image: &[u8],
    name: [u8; 3],
    direction: u8,
    count: u8,
) -> Result<ActiveRecords, &'static str> {
    if image.len() != EEPROM_BYTES || count > 99 || direction > 1 {
        return Err("invalid active survey bounds");
    }
    let end = u16::from_be_bytes([image[0x32], image[0x33]]);
    let start = usize::from(end)
        .checked_sub(13 + 35 * usize::from(count))
        .filter(|s| *s >= SURVEY_START)
        .ok_or("inconsistent survey count")?;
    let mut cursor = SURVEY_START;
    while cursor < start {
        let header = image
            .get(cursor..cursor + 13)
            .ok_or("short preceding section")?;
        if !header.starts_with(b"\x05DYe") {
            return Err("invalid preceding header");
        }
        cursor += 13;
        loop {
            if cursor + 35 > start {
                return Err("active section not on a record boundary");
            }
            let record = &image[cursor..cursor + 35];
            if !record.starts_with(b"9CM") || record[3] > 3 || &record[32..] != b"_\x19#" {
                return Err("invalid preceding record");
            }
            cursor += 35;
            if record[3] == 3 {
                break;
            }
        }
    }
    let header: [u8; 13] = image[start..start + 13].try_into().unwrap();
    if !header.starts_with(b"\x05DYe") || header[9..12] != name || header[12] != direction {
        return Err("different active section");
    }
    let mut last: Option<[u8; 35]> = None;
    let mut previous = None;
    for record in image[start + 13..usize::from(end)]
        .as_chunks::<35>()
        .0
        .iter()
    {
        if !record.starts_with(b"9CM\x02") || &record[32..] != b"_\x19#" {
            return Err("invalid live shot");
        }
        previous = last;
        last = Some(*record);
    }
    Ok(ActiveRecords {
        end,
        header_at: start as u16,
        header,
        last,
        previous,
        raw_allocator: image[0x35],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(records: &[u8]) -> Vec<u8> {
        let mut image = vec![255; EEPROM_BYTES];
        image[SURVEY_START..SURVEY_START + records.len()].copy_from_slice(records);
        image[END_POINTER_OFFSET..END_POINTER_OFFSET + 2]
            .copy_from_slice(&((SURVEY_START + records.len()) as u16).to_be_bytes());
        image
    }
    fn shot() -> [u8; 35] {
        let mut record = [0; 35];
        record[..4].copy_from_slice(&[57, 67, 77, 2]);
        record[32..].copy_from_slice(&[95, 25, 35]);
        record
    }

    #[test]
    fn bounded_fields_preserve_raw_names_and_patch_byte_order() {
        let header = encode_header([26, 11, 29, 18, 59], [0, 255, b'A'], 1).unwrap();
        assert_eq!(header, [5, 68, 89, 101, 26, 11, 29, 18, 59, 0, 255, 65, 1]);
        let decoded = Header::parse(&header).unwrap();
        assert_eq!(decoded.date(), [26, 11, 29, 18, 59]);
        assert_eq!(decoded.name(), [0, 255, b'A']);
        assert_eq!(decoded.direction(), 1);
        assert!(encode_header([0; 5], [0; 3], 2).is_err());
        let mut record = shot();
        record[18..26].copy_from_slice(&dimensions_patch([1, 256, 65535, 0]));
        record[31..32].copy_from_slice(&marker_patch(255));
        let decoded = Record::parse(&record).unwrap();
        assert_eq!(decoded.dimensions(), [1, 256, 65535, 0]);
        assert_eq!(decoded.marker(), 255);
        assert_eq!(&end_record()[..4], &[57, 67, 77, 3]);
        assert_eq!(&end_record()[4..32], &[0; 28]);
        assert_eq!(&end_record()[32..], &[95, 25, 35]);
        assert!(!live_record(&end_record()));
        assert!(append_or_close_record(&end_record()));
    }

    #[test]
    fn original_startup_checks_only_the_eligible_pointer_and_eos_prefix() {
        for end in [0, 800, 834, 65501, 65535] {
            assert_eq!(
                boot_repair(end, |_| -> Result<u8, ()> { panic!("unexpected read") }),
                Ok(false)
            );
        }
        for (end, first) in [(835, 800), (836, 801), (65500, 65465)] {
            for mismatch in 0..=4 {
                let mut reads = Vec::new();
                let repair = boot_repair(end, |at| {
                    let i = reads.len();
                    reads.push(at);
                    Ok::<_, ()>(if i == mismatch { 0 } else { [57, 67, 77, 3][i] })
                });
                assert_eq!(repair, Ok(mismatch < 4));
                assert_eq!(
                    reads,
                    (first..first + (mismatch + 1).min(4) as u16).collect::<Vec<_>>()
                );
            }
            for bad in 0..4 {
                let mut reads = 0;
                let repair = boot_repair(end, |at| {
                    assert_eq!(at, first + reads);
                    reads += 1;
                    if at == first + bad {
                        Err(at)
                    } else {
                        Ok([57, 67, 77, 3][(at - first) as usize])
                    }
                });
                assert_eq!(repair, Err(first + bad));
                assert_eq!(reads, bad + 1);
            }
        }
    }

    #[test]
    fn tolerant_index_and_strict_framing_remain_distinct() {
        let header = encode_header([26, 11, 29, 18, 59], *b"ABC", 0).unwrap();
        let mut bytes = header.to_vec();
        assert_eq!(framed_tail(&image(&bytes), true), BootTail::NeedsService);
        bytes.extend_from_slice(&shot());
        assert_eq!(framed_tail(&image(&bytes), true), BootTail::AppendEnd);
        bytes.extend_from_slice(&end_record());
        let snapshot = image(&bytes);
        let mut progress = Vec::new();
        let (rows, count) = scan_index::<30>(&snapshot, &mut |n| progress.push(n)).unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            rows[0],
            SectionIndex {
                date: [26, 11, 29, 18, 59],
                name: *b"ABC",
                direction: 0,
                first_shot: 813,
                shot_count: 1
            }
        );
        assert_eq!(progress, [48, 83]);
        assert_eq!(framed_tail(&snapshot, true), BootTail::Complete);
        bytes.push(0);
        assert_eq!(framed_tail(&image(&bytes), true), BootTail::NeedsService);
    }

    #[test]
    fn active_framing_returns_observations_without_storage_authority() {
        let header = encode_header([26, 11, 29, 18, 59], *b"ABC", 0).unwrap();
        let mut first = shot();
        first[31] = 7;
        let mut second = shot();
        second[31] = 8;
        let bytes = [header.as_slice(), first.as_slice(), second.as_slice()].concat();
        let mut snapshot = image(&bytes);
        snapshot[MARKER_ALLOCATOR_OFFSET] = 9;
        let active = active_tail(&snapshot, *b"ABC", 0, 2).unwrap();
        assert_eq!(active.header_at, 800);
        assert_eq!(active.end, 883);
        assert_eq!(active.previous, Some(first));
        assert_eq!(active.last, Some(second));
        assert_eq!(active.raw_allocator, 9);
        assert!(active_tail(&snapshot, *b"XYZ", 0, 2).is_err());
        assert!(active_tail(&snapshot, *b"ABC", 1, 2).is_err());
        assert!(active_tail(&snapshot, *b"ABC", 0, 1).is_err());
        assert!(active_tail(&snapshot, *b"ABC", 255, 2).is_err());
    }
}
