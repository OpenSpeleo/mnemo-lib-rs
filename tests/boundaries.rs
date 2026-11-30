#![cfg(feature = "models")]

//! Additional characterizations of the pinned Python implementation, separate
//! from the one-to-one upstream suite. These are not firmware behavior claims.
use mnemo_lib_rs::{DmpError, DmpFile, IntegerBuffer, Section, Shot, ShotType, encode_int16_be};
use serde_json::json;
use time::macros::date;
fn example() -> DmpFile {
    DmpFile::parse(include_str!("fixtures/test_v5.dmp")).unwrap()
}
#[test]
fn integral_rounding_and_negative_high_token_quirk() {
    for (n, expected) in [
        (2.5, [0, 2]),
        (3.5, [0, 4]),
        (-2.5, [-1, -2]),
        (-128.0, [-1, -128]),
        (-255.0, [-1, 1]),
        (-256.0, [-2, 0]),
    ] {
        assert_eq!(encode_int16_be(n).unwrap(), expected);
    }
}
#[test]
fn nonfinite_encoding_is_rejected() {
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(encode_int16_be(v).is_err());
    }
}
#[test]
fn known_malformed_eos_is_preserved() {
    let file = DmpFile::parse(include_str!("fixtures/test_v5_buggy_EOS.dmp")).unwrap();
    assert!(
        file.sections
            .iter()
            .flat_map(|s| &s.shots)
            .any(|s| s.shot_type == ShotType::EndOfSurvey
                && s.head_in == 180.0
                && s.head_out == 180.0)
    );
}
#[test]
fn versioned_shot_lengths_and_v3_read_asymmetry() {
    let mut shot = example().sections[0].shots[0].clone();
    shot.marker_idx = 7;
    shot.temperature = Some(25.3);
    for (version, length) in [(2, 16), (3, 21), (4, 29), (5, 35)] {
        let tokens = shot.to_tokens(version).unwrap();
        assert_eq!(tokens.len(), length);
        let read = Shot::from_tokens(version, &tokens).unwrap();
        if version == 3 {
            assert_eq!(read.temperature, None);
            assert_eq!(read.marker_idx, 0);
        } else {
            assert_eq!(read.marker_idx, 7);
        }
    }
}
#[test]
fn whole_file_versions_three_and_four_remain_unsupported() {
    for version in [3, 4] {
        assert!(matches!(
            DmpFile::from_tokens(&[version]),
            Err(DmpError::UnsupportedVersion(_))
        ));
    }
}
#[test]
fn json_clamps_negative_depth_and_length() {
    let mut value = serde_json::to_value(example().sections[0].shots[0].clone()).unwrap();
    value["depth_in"] = json!(-1.5);
    value["depth_out"] = json!("-2");
    value["length"] = json!(-3);
    let shot: Shot = serde_json::from_value(value).unwrap();
    assert_eq!(
        (shot.depth_in, shot.depth_out, shot.length),
        (0.0, 0.0, 0.0)
    );
}
#[test]
fn json_rejects_unknown_fields_and_invalid_ranges() {
    let shot = serde_json::to_value(example().sections[0].shots[0].clone()).unwrap();
    for (field, value) in [
        ("unknown", json!(true)),
        ("head_in", json!(360.0)),
        ("pitch_in", json!(91.0)),
        ("left", json!(-1.0)),
        ("temperature", json!(50.0)),
        ("seconds", json!(60)),
    ] {
        let mut bad = shot.clone();
        bad[field] = value;
        assert!(serde_json::from_value::<Shot>(bad).is_err(), "{field}");
    }
}
#[test]
fn normal_parse_ignores_unfinished_trailing_section() {
    let mut section = example().sections[0].clone();
    section
        .shots
        .retain(|s| s.shot_type != ShotType::EndOfSurvey);
    let file = DmpFile {
        sections: vec![section],
    };
    assert!(
        DmpFile::parse(&file.to_dmp().unwrap())
            .unwrap()
            .sections
            .is_empty()
    );
}
#[test]
fn explicit_repair_restores_date_and_missing_eos() {
    let mut section = example().sections[0].clone();
    section
        .shots
        .retain(|s| s.shot_type != ShotType::EndOfSurvey);
    let file = DmpFile {
        sections: vec![section],
    };
    let date = date!(2025 - 02 - 17);
    let repaired = DmpFile::parse_repair(&file.to_dmp().unwrap(), date).unwrap();
    assert_eq!(repaired.sections[0].date, date.midnight());
    assert_eq!(repaired.sections[0].shots.len(), 2);
    assert_eq!(
        repaired.sections[0].shots.last().unwrap().shot_type,
        ShotType::EndOfSurvey
    );
}
#[test]
fn bad_magic_is_rejected_without_panicking() {
    let mut tokens = example().sections[0].shots[0].to_tokens(5).unwrap();
    tokens[0] = 0;
    assert!(Shot::from_tokens(5, &tokens).is_err());
}
#[test]
fn decoder_preserves_day31_rejection_but_json_accepts_it() {
    let mut section = example().sections[0].clone();
    section.date = date!(2025 - 01 - 31).midnight();
    assert!(serde_json::from_value::<Section>(serde_json::to_value(&section).unwrap()).is_ok());
    assert!(Section::from_tokens(&section.to_tokens().unwrap()).is_err());
}
#[test]
fn truncated_section_header_fails() {
    for n in 0..13 {
        assert!(Section::from_tokens(&example().sections[0].to_tokens().unwrap()[..n]).is_err());
    }
}
#[test]
fn short_final_record_is_ignored_by_section_decoder() {
    let section = example().sections[0].clone();
    let mut tokens = section.to_tokens().unwrap();
    tokens.extend([57, 67, 77]);
    assert_eq!(Section::from_tokens(&tokens).unwrap(), section);
}
#[test]
fn failed_single_read_advances_cursor_while_bulk_read_does_not() {
    let mut b = IntegerBuffer::new(vec![]);
    assert!(b.read_one().is_err());
    assert_eq!(b.cursor, 1);
    let mut b = IntegerBuffer::new(vec![1]);
    assert!(b.read(2).is_err());
    assert_eq!(b.cursor, 0);
}
#[test]
fn empty_and_noninteger_text_fail_explicitly() {
    for text in ["", ";", "1;x;", "5;999999999999999999999999999999999999;"] {
        assert!(DmpFile::parse(text).is_err());
    }
}
#[test]
fn integer_overflow_returns_error() {
    let mut b = IntegerBuffer::new(vec![i64::MAX, 255]);
    assert!(b.read_int16_be().is_err());
}
#[test]
fn calendar_tokens_cannot_wrap_into_valid_dates() {
    let section = example().sections[0].clone();
    for (index, bad) in [
        (5, 4_294_967_297_i64),
        (7, 4_294_967_296),
        (8, 4_294_967_296),
        (5, -4_294_967_295),
        (7, -4_294_967_296),
        (8, -4_294_967_296),
    ] {
        let mut tokens = section.to_tokens().unwrap();
        tokens[index] = bad;
        assert!(
            Section::from_tokens(&tokens).is_err(),
            "index={index}, value={bad}"
        );
    }
}
#[test]
fn file_serialization_has_upstream_trailer_and_lf() {
    assert!(
        example()
            .to_dmp()
            .unwrap()
            .ends_with("77;78;50;79;118;101;114;\n")
    );
    let v2 = DmpFile::parse(include_str!("fixtures/test_v2.dmp")).unwrap();
    assert!(!v2.to_dmp().unwrap().ends_with("77;78;50;79;118;101;114;\n"));
}
