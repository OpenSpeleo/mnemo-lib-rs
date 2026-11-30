#![cfg(feature = "cli")]
// Port of upstream tests/commands at e2faaa1; see README.md.
#![allow(non_snake_case)] // Preserve parameterized upstream case names.
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}
fn digest(path: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}
fn invoke(command: &str, input: &Path, output: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mnemo"))
        .arg(command)
        .arg("--input_file")
        .arg(input)
        .arg(if command == "split" {
            "--output_directory"
        } else {
            "--output_file"
        })
        .arg(output)
        .args(extra)
        .output()
        .unwrap()
}
fn code(result: Output, expected: i32) {
    assert_eq!(
        result.status.code(),
        Some(expected),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
fn correct_case(name: &str, extra: &[&str], expected: i32, unchanged: Option<bool>) {
    let dir = TempDir::new().unwrap();
    let input = fixture(name);
    let out = dir.path().join("out.dmp");
    code(invoke("correct", &input, &out, extra), expected);
    if let (0, Some(same)) = (expected, unchanged) {
        assert_eq!(digest(&input) == digest(&out), same);
    }
}
fn check_split(name: &str, input: &Path, dir: &Path, extra: &[&str]) {
    code(invoke("split", input, dir, extra), 0);
    let hashes: serde_json::Value =
        serde_json::from_str(include_str!("split-hashes.json")).unwrap();
    let expected = hashes[name].as_array().unwrap();
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    assert_eq!(files.len(), expected.len());
    for (index, (file, hash)) in files.iter().zip(expected).enumerate() {
        assert_eq!(
            file.file_name().unwrap().to_str().unwrap(),
            format!("{name}.{}.dmp", index + 1)
        );
        assert_eq!(digest(file), hash.as_str().unwrap());
    }
}

macro_rules! fixture_suite {
    ($module:ident, $file:literal) => {
        mod $module {
            use super::*;
            mod convert {
                use super::*;
                #[test]
                fn test_convert_succesfull() {
                    let dir = TempDir::new().unwrap();
                    let out = dir.path().join("out.json");
                    let input = fixture($file);
                    code(invoke("convert", &input, &out, &["--format=json"]), 0);
                    // Strengthen upstream's status-only check with its JSON oracle.
                    let actual: serde_json::Value =
                        serde_json::from_slice(&fs::read(&out).unwrap()).unwrap();
                    let expected: serde_json::Value =
                        serde_json::from_slice(&fs::read(input.with_extension("json")).unwrap())
                            .unwrap();
                    assert_eq!(actual, expected);
                    code(invoke("convert", &input, &out, &["--format=json", "-w"]), 0);
                    code(
                        invoke("convert", &input, &out, &["--format=json", "--overwrite"]),
                        0,
                    );
                }
                #[test]
                fn test_no_overwrite_failure() {
                    let input = fixture($file);
                    code(invoke("convert", &input, &input, &["--format=json"]), 1);
                }
                #[test]
                fn test_convert_file_doesnt_exist() {
                    let d = TempDir::new().unwrap();
                    code(
                        invoke(
                            "convert",
                            &d.path().join("missing"),
                            &d.path().join("out"),
                            &["--format=json"],
                        ),
                        1,
                    );
                }
                #[test]
                fn test_unknown_format_failure() {
                    let d = TempDir::new().unwrap();
                    code(
                        invoke(
                            "convert",
                            &fixture($file),
                            &d.path().join("out"),
                            &["--format=bin"],
                        ),
                        2,
                    );
                }
            }
            mod correct {
                use super::*;
                #[test]
                fn test_convert_file_doesnt_exist() {
                    let d = TempDir::new().unwrap();
                    code(
                        invoke(
                            "correct",
                            &d.path().join("missing"),
                            &d.path().join("out"),
                            &[],
                        ),
                        1,
                    );
                }
                #[test]
                fn test_empty_command_do_nothing() {
                    let d = TempDir::new().unwrap();
                    let input = fixture($file);
                    let out = d.path().join("out.dmp");
                    for extra in [&[][..], &["-w"][..], &["--overwrite"][..]] {
                        code(invoke("correct", &input, &out, extra), 0);
                        assert_eq!(digest(&input), digest(&out));
                    }
                }
                #[test]
                fn test_no_overwrite_failure() {
                    let input = fixture($file);
                    code(invoke("correct", &input, &input, &[]), 1);
                }
                #[test]
                fn test_change_date_0_2025_02_17() {
                    correct_case($file, &["--date=2025-02-17"], 0, Some(false));
                }
                #[test]
                fn test_change_date_1_2025_02_30() {
                    correct_case($file, &["--date=2025-02-30"], 2, None);
                }
                #[test]
                fn test_change_date_2_abcd_ef_gh() {
                    correct_case($file, &["--date=abcd-ef-gh"], 2, None);
                }
                #[test]
                fn test_change_date_3_2100_12_12() {
                    correct_case($file, &["--date=2100-12-12"], 2, None);
                }
                #[test]
                fn test_scale_length_0_0_6() {
                    correct_case($file, &["--length_scaling=0.6"], 0, None);
                }
                #[test]
                fn test_scale_length_1_1_0() {
                    correct_case($file, &["--length_scaling=1.0"], 0, Some(true));
                }
                #[test]
                fn test_scale_length_2_1_6() {
                    correct_case($file, &["--length_scaling=1.6"], 0, None);
                }
                #[test]
                fn test_scale_length_3_0_0() {
                    correct_case($file, &["--length_scaling=0.0"], 2, None);
                }
                #[test]
                fn test_scale_length_4__1_2() {
                    correct_case($file, &["--length_scaling=-1.2"], 2, None);
                }
                #[test]
                fn test_scale_length_5_abc() {
                    correct_case($file, &["--length_scaling=abc"], 2, None);
                }
                #[test]
                fn test_reverse_azimuth() {
                    correct_case($file, &["--reverse_azimuth"], 0, Some(false));
                }
                #[test]
                fn test_compass_offset_0_0() {
                    correct_case($file, &["--compass_offset=0"], 0, Some(true));
                }
                #[test]
                fn test_depth_offset_0_0_0() {
                    correct_case($file, &["--depth_offset=0.0"], 0, Some(true));
                }
                #[test]
                fn test_depth_offset_1__1_0() {
                    correct_case($file, &["--depth_offset=-1.0"], 0, Some(false));
                }
                #[test]
                fn test_depth_offset_2_1_6() {
                    correct_case($file, &["--depth_offset=1.6"], 0, Some(false));
                }
                #[test]
                fn test_depth_offset_3_abc() {
                    correct_case($file, &["--depth_offset=abc"], 2, None);
                }
            }
            mod split {
                use super::*;
                #[test]
                fn test_successful_split() {
                    let d = TempDir::new().unwrap();
                    let input = fixture($file);
                    for extra in [&[][..], &["-w"][..], &["--overwrite"][..]] {
                        check_split($file, &input, d.path(), extra);
                    }
                }
                #[test]
                fn test_no_overwrite_failure() {
                    let d = TempDir::new().unwrap();
                    let input = fixture($file);
                    check_split($file, &input, d.path(), &[]);
                    code(invoke("split", &input, d.path(), &[]), 1);
                }
                #[test]
                fn test_slit_file_doesnt_exist() {
                    let d = TempDir::new().unwrap();
                    code(invoke("split", &d.path().join("missing"), d.path(), &[]), 1);
                }
                #[test]
                fn test_slit_file_into_directory_doesnt_exist() {
                    let d = TempDir::new().unwrap();
                    code(
                        invoke("split", &fixture($file), &d.path().join("missing"), &[]),
                        1,
                    );
                }
            }
        }
    };
}
fixture_suite!(v2, "test_v2.dmp");
fixture_suite!(v5, "test_v5.dmp");
fixture_suite!(buggy_eos, "test_v5_buggy_EOS.dmp");
