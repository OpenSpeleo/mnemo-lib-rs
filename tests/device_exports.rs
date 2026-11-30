#![cfg(feature = "device")]
//! Original-execution oracle identity and derivation are in fixtures/device/provenance.json.
use mnemo_lib_rs::device::exports::EEPROM_BYTES;
use mnemo_lib_rs::device::exports::ExportError;
use mnemo_lib_rs::device::exports::ExportFormat;
use mnemo_lib_rs::device::exports::NativeImage;
use mnemo_lib_rs::device::exports::SURVEY_START;

const STREAM: &[u8] = include_bytes!("fixtures/device/typical.records");
const TYPICAL: &[u8] = include_bytes!("fixtures/device/typical.csv");
const MAXIMUM: &[u8] = include_bytes!("fixtures/device/maximum.csv");

fn image(stream: &[u8]) -> Vec<u8> {
    let mut result = vec![0xff; EEPROM_BYTES];
    let end = SURVEY_START + stream.len();
    result[0x32..0x34].copy_from_slice(&u16::try_from(end).unwrap().to_be_bytes());
    result[SURVEY_START..end].copy_from_slice(stream);
    result
}

fn export(data: &[u8], format: ExportFormat) -> Vec<u8> {
    let mut output = Vec::new();
    NativeImage::new(data)
        .unwrap()
        .write_to(format, &mut output)
        .unwrap();
    output
}

#[test]
fn original_csv_responses_and_absolute_item_selection() {
    let maximum = include_bytes!("fixtures/device/maximum.records");
    let mut stream = STREAM.to_vec();
    stream.extend_from_slice(maximum);
    let data = image(&stream);
    assert_eq!(
        export(&data, ExportFormat::Csv { first_shot: None }),
        [TYPICAL, MAXIMUM].concat()
    );
    let at = u16::try_from(SURVEY_START + STREAM.len() + 13).unwrap();
    assert_eq!(
        export(
            &data,
            ExportFormat::Csv {
                first_shot: Some(at)
            }
        ),
        MAXIMUM
    );
}

#[test]
fn wire_formats_preserve_negatives_in_band_markers_and_empty_download() {
    let data = image(b"\x80\xffMN2Over\0");
    assert_eq!(
        export(&data, ExportFormat::Usb),
        b"\x80\xffMN2Over\0MN2Over"
    );
    assert_eq!(
        export(&data, ExportFormat::HttpDmp),
        b"-128;-1;77;78;50;79;118;101;114;0;"
    );
    assert_eq!(export(&image(b""), ExportFormat::Usb), b"MN2Over");
    assert!(export(&image(b""), ExportFormat::HttpDmp).is_empty());
}

#[test]
fn non_utf8_section_name_ends_at_first_nul() {
    let mut stream = STREAM.to_vec();
    stream[9..12].copy_from_slice(&[0xe9, 0, b'Z']);
    let csv = export(&image(&stream), ExportFormat::Csv { first_shot: None });
    let mut lines = csv.split(|&byte| byte == b'\n');
    lines.next();
    assert!(lines.next().unwrap().starts_with(b"\xe9,STD,"));
    assert!(lines.next().unwrap().starts_with(b"\xe9,EOC,"));
}

#[test]
fn source_errors_precede_output_and_never_consume_stale_bytes() {
    let mut data = image(STREAM);
    assert!(matches!(
        NativeImage::new(&data[1..]),
        Err(ExportError::WrongImageSize(_))
    ));
    data[0x32..0x34].copy_from_slice(&799u16.to_be_bytes());
    assert!(matches!(
        NativeImage::new(&data),
        Err(ExportError::InvalidEnd(799))
    ));
    let cut = SURVEY_START + STREAM.len() - 1;
    data[0x32..0x34].copy_from_slice(&(cut as u16).to_be_bytes());
    let mut output = Vec::new();
    let error = NativeImage::new(&data)
        .unwrap()
        .write_to(ExportFormat::Csv { first_shot: None }, &mut output);
    assert!(matches!(error, Err(ExportError::DamagedShot(_))));
    assert!(output.is_empty());
    let valid = image(STREAM);
    let error = NativeImage::new(&valid).unwrap().write_to(
        ExportFormat::Csv {
            first_shot: Some(9),
        },
        &mut output,
    );
    assert!(matches!(error, Err(ExportError::MissingSection(9))));
    assert!(output.is_empty());
}

#[test]
fn byte_at_ffff_is_outside_the_largest_declared_stream() {
    let mut data = vec![0x81; EEPROM_BYTES];
    data[0x32..0x34].copy_from_slice(&u16::MAX.to_be_bytes());
    data[0xffff] = 42;
    let usb = export(&data, ExportFormat::Usb);
    assert_eq!(usb.len(), 65535 - SURVEY_START + 7);
    assert!(usb.ends_with(b"\x81MN2Over"));
}

#[test]
fn streaming_json_matches_the_independent_file_fixtures() {
    for (dmp, expected) in [
        (
            include_str!("fixtures/test_v5.dmp"),
            include_bytes!("fixtures/test_v5.json").as_slice(),
        ),
        (
            include_str!("fixtures/test_v5_buggy_EOS.dmp"),
            include_bytes!("fixtures/test_v5_buggy_EOS.json").as_slice(),
        ),
    ] {
        // This only restores the original bytes from the independent fixture;
        // it does not ask the replacement codec to generate its own oracle.
        let mut records: Vec<u8> = dmp
            .trim()
            .trim_end_matches(';')
            .split(';')
            .map(|token| token.parse::<i16>().unwrap() as u8)
            .collect();
        assert!(records.ends_with(b"MN2Over"));
        records.truncate(records.len() - 7);
        assert_eq!(export(&image(&records), ExportFormat::Json), expected);
    }
}

#[test]
fn streaming_export_propagates_transport_failure() {
    struct Closed;
    impl std::io::Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    for format in [
        ExportFormat::Usb,
        ExportFormat::HttpDmp,
        ExportFormat::Csv { first_shot: None },
        ExportFormat::Json,
    ] {
        let error = NativeImage::new(&image(STREAM))
            .unwrap()
            .write_to(format, Closed)
            .unwrap_err();
        assert!(matches!(error, ExportError::Output(error)
            if error.kind() == std::io::ErrorKind::BrokenPipe));
    }
}

#[test]
fn device_calendar_preserves_gregorian_dates_and_minute_precision() {
    for (date, expected) in [
        ([24, 2, 29, 23, 59], Some("2024-02-29 23:59")),
        ([26, 1, 31, 0, 0], Some("2026-01-31 00:00")),
        ([0, 2, 29, 0, 0], Some("2000-02-29 00:00")),
        ([100, 2, 29, 0, 0], None),
        ([23, 2, 29, 0, 0], None),
        ([24, 0, 1, 0, 0], None),
        ([24, 13, 1, 0, 0], None),
        ([24, 4, 31, 0, 0], None),
        ([24, 1, 1, 24, 0], None),
        ([24, 1, 1, 0, 60], None),
    ] {
        let mut records = STREAM.to_vec();
        records[4..9].copy_from_slice(&date);
        let snapshot = image(&records);
        let mut output = Vec::new();
        let result = NativeImage::new(&snapshot)
            .unwrap()
            .write_to(ExportFormat::Json, &mut output);
        if let Some(expected) = expected {
            result.unwrap();
            let json: serde_json::Value = serde_json::from_slice(&output).unwrap();
            assert_eq!(json[0]["date"], expected);
        } else {
            assert!(result.is_err(), "{date:?}");
        }
    }
}
