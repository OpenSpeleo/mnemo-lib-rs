#![cfg(feature = "models")]

//! Port of both tests/test_read.py cases, each expanded over all three fixtures.
use mnemo_lib_rs::DmpFile;
use sha2::{Digest, Sha256};
fn fixture(name: &str, extension: &str) -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(format!("{name}.{extension}")),
    )
    .unwrap()
}
fn export(name: &str) {
    let dmp = DmpFile::parse(&fixture(name, "dmp")).unwrap();
    let expected: serde_json::Value = serde_json::from_str(&fixture(name, "json")).unwrap();
    assert_eq!(serde_json::to_value(dmp).unwrap(), expected);
}
fn round_trip(name: &str) {
    let original = DmpFile::parse(&fixture(name, "dmp")).unwrap();
    let rewritten = original.to_dmp().unwrap();
    let target = DmpFile::parse(&rewritten).unwrap();
    assert_eq!(
        Sha256::digest(target.to_json().unwrap().as_bytes()),
        Sha256::digest(fixture(name, "json").as_bytes())
    );
}
#[test]
fn export_to_json_v2() {
    export("test_v2");
}
#[test]
fn export_to_json_v5() {
    export("test_v5");
}
#[test]
fn export_to_json_v5_buggy_eos() {
    export("test_v5_buggy_EOS");
}
#[test]
fn round_trip_v2() {
    round_trip("test_v2");
}
#[test]
fn round_trip_v5() {
    round_trip("test_v5");
}
#[test]
fn round_trip_v5_buggy_eos() {
    round_trip("test_v5_buggy_EOS");
}
