#![cfg(feature = "models")]

use mnemo_lib_rs::{
    DmpError, DmpFile, Section, Shot, ShotType, commands::Corrections, parse_tokens,
    try_split_dmp_in_sections,
};
use serde_json::{Value, json};
#[cfg(feature = "cli")]
use std::process::Command;
use std::{fs, path::Path};
use tempfile::tempdir;
use time::macros::date;

const HEADER: [i64; 13] = [5, 68, 89, 101, 24, 2, 29, 4, 5, 65, 48, 49, 0];

#[test]
fn repair_skips_corrupt_dates_and_adds_only_missing_end_records() {
    let mut broken = HEADER;
    broken[4..9].fill(255);
    let mut shot = vec![57, 67, 77, 2];
    shot.extend([0; 28]);
    shot.extend([95, 25, 35]);
    let mut eos = shot.clone();
    eos[3] = 3;
    let first = [broken.as_slice(), &shot].concat();
    let second = [HEADER.as_slice(), &shot, &eos].concat();
    let both = [&first[..], &second].concat();
    assert_eq!(try_split_dmp_in_sections(&both).unwrap(), [&first, &second]);
    let date = date!(2025 - 03 - 01);
    let expected = [
        &[5, 68, 89, 101, 25, 3, 1, 0, 0, 65, 48, 49, 0][..],
        &shot,
        &eos,
    ]
    .concat();
    let expected = [&expected[..], &expected, &mnemo_lib_rs::MN2OVER].concat();
    let repaired = DmpFile::repair_tokens(&both, date).unwrap();
    assert_eq!(repaired.to_tokens().unwrap(), expected);
    assert!(repaired.sections[0].shots[1].hours.is_none());
    assert_eq!(repaired.sections[1].shots[1].hours, Some(0));
    assert!(matches!(
        DmpFile::repair_tokens(&[2], date),
        Err(DmpError::RepairUnavailable)
    ));
    assert!(DmpFile::repair_tokens(&HEADER, date).is_err());
    assert!(Section::from_tokens_uncorrupt(&first).is_ok());
}

#[test]
fn file_methods_match_text_token_and_json_apis() {
    let dir = tempdir().unwrap();
    let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_v5.dmp");
    let file = DmpFile::from_dmp(&original).unwrap();
    let output = dir.path().join("survey");
    file.write_json(&output).unwrap();
    assert_eq!(
        fs::read(&output).unwrap(),
        fs::read(original.with_extension("json")).unwrap()
    );
    file.write_dmp(&output).unwrap();
    assert_eq!(fs::read(&output).unwrap(), fs::read(&original).unwrap());
    let date = date!(2025 - 03 - 01);
    let repaired = DmpFile::from_dmp_repair(&output, date).unwrap();
    assert_eq!(
        repaired,
        DmpFile::repair_tokens(&file.to_tokens().unwrap(), date).unwrap()
    );
    assert!(repaired.sections.iter().all(|s| s.date.date() == date));
    assert!(DmpFile::from_dmp(dir.path().join("missing")).is_err());
}

#[test]
fn numeric_inputs_and_unicode_names() {
    let mut value: Value = serde_json::from_str(include_str!("fixtures/shot.json")).unwrap();
    for (field, v) in [
        ("type", json!(2.0)),
        ("head_in", json!("12.5")),
        ("length", json!(" ١_٠.٢ ")),
        ("marker_idx", json!(4294967296_i64)),
        ("minutes", json!("15.0")),
        ("depth_out", json!(-1)),
    ] {
        value[field] = v;
    }
    let shot: Shot = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(shot.shot_type, ShotType::Standard);
    assert_eq!(
        (shot.head_in, shot.length, shot.depth_out),
        (12.5, 10.2, 0.)
    );
    assert_eq!(shot.minutes, Some(15));
    assert_eq!(
        Shot::from_tokens(5, &shot.to_tokens(5).unwrap())
            .unwrap()
            .marker_idx,
        4294967296
    );
    assert_eq!(parse_tokens(";; +٠_٢;-１２;").unwrap(), [2, -12]);
    for bad in ["1__2", "_12", "12_", "1._2", ".2"] {
        assert!(parse_tokens(bad).is_err());
    }
    let section: Section = serde_json::from_value(json!({
        "date":"2024-02-29 04:05", "direction":true, "name":"Å水💧", "shots":[value], "version":5
    }))
    .unwrap();
    assert_eq!(
        Section::from_tokens(&section.to_tokens().unwrap())
            .unwrap()
            .name,
        "Å水💧"
    );
}

#[test]
fn corrections_change_actual_tokens_including_eos() {
    let mut source = vec![2, 24, 2, 29, 4, 5, 65, 48, 49, 0, 2, 14, 6, 0, 100];
    source.extend([0; 11]);
    source.push(3);
    source.extend([0; 15]);
    let mut file = DmpFile::from_tokens(&source).unwrap();
    Corrections {
        compass_offset: Some(2),
        ..Default::default()
    }
    .apply(&mut file)
    .unwrap();
    source[11..15].copy_from_slice(&[0, 10, 0, 120]);
    source[27..31].copy_from_slice(&[0, 20, 0, 20]);
    assert_eq!(file.to_tokens().unwrap(), source);
}

#[cfg(feature = "cli")]
#[test]
fn cli_short_version_and_separate_negative_depth() {
    let cli = env!("CARGO_BIN_EXE_mnemo");
    let version = Command::new(cli).arg("-v").output().unwrap();
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8(version.stdout).unwrap(),
        "mnemo_lib version: 0.0.9\n"
    );
    let dir = tempdir().unwrap();
    let out = dir.path().join("corrected.dmp");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_v2.dmp");
    let correction = Command::new(cli)
        .arg("correct")
        .arg("-i")
        .arg(fixture)
        .arg("-o")
        .arg(&out)
        .args(["--depth_offset", "-1.6"])
        .output()
        .unwrap();
    assert!(correction.status.success(), "{:?}", correction.stderr);
    assert!(out.is_file());
}

#[test]
fn fixture_provenance() {
    use sha2::{Digest, Sha256};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for line in include_str!("../docs/SHA256SUMS").lines() {
        let (expected, name) = line.split_once("  ").unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(fs::read(root.join(name)).unwrap())),
            expected,
            "{name}"
        );
    }
}

#[test]
fn json_dates_require_a_four_digit_positive_year() {
    let mut section: Value = serde_json::from_str(include_str!("fixtures/section.json")).unwrap();
    for date in ["0000-01-01 00:00", "24-01-01 00:00", "+10000-01-01 00:00"] {
        section["date"] = json!(date);
        assert!(
            serde_json::from_value::<Section>(section.clone()).is_err(),
            "{date}"
        );
    }
}

#[test]
fn unpadded_json_date_round_trips_to_canonical_minutes() {
    let mut section: Value = serde_json::from_str(include_str!("fixtures/section.json")).unwrap();
    section["date"] = json!("2024-2-9  4:5");
    let section: Section = serde_json::from_value(section).unwrap();
    assert_eq!(
        serde_json::to_value(section).unwrap()["date"],
        "2024-02-09 04:05"
    );
}

#[cfg(feature = "cli")]
#[test]
fn cli_accepts_python_decimal_spellings() {
    let dir = tempdir().unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_v2.dmp");
    for (index, extra) in [
        [
            "--length_scaling=1_0",
            "--compass_offset=٣",
            "--depth_offset= -1 ",
        ],
        [
            "--length_scaling=10",
            "--compass_offset=3",
            "--depth_offset=-1",
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let result = Command::new(env!("CARGO_BIN_EXE_mnemo"))
            .arg("correct")
            .arg("-i")
            .arg(&fixture)
            .arg("-o")
            .arg(dir.path().join(index.to_string()))
            .args(extra)
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result.stderr);
    }
    assert_eq!(
        fs::read(dir.path().join("0")).unwrap(),
        fs::read(dir.path().join("1")).unwrap()
    );
}

#[cfg(all(unix, feature = "cli"))]
#[test]
fn external_action_receives_arguments_and_returns_its_status() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir().unwrap();
    let action = dir.path().join("mnemo-probe");
    fs::write(&action, "#!/bin/sh\n[ \"$#\" -eq 2 ] && [ \"$1\" = 'two words' ] && [ \"$2\" = '--test' ] && exit 37\nexit 4\n").unwrap();
    fs::set_permissions(&action, fs::Permissions::from_mode(0o755)).unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_mnemo"))
            .env("PATH", dir.path())
            .args(args)
            .output()
            .unwrap()
            .status
            .code()
    };
    assert_eq!(invoke(&["probe", "two words", "--test"]), Some(37));
    assert_eq!(invoke(&["missing"]), Some(2));
}
