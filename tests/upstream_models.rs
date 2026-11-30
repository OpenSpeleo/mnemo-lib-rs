#![cfg(feature = "models")]

//! Port of tests/test_models.py at the pinned upstream revision.
use mnemo_lib_rs::{DmpFile, Section, Shot};
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(root.join("tests/fixtures").join(name)).unwrap()
}
fn shot_one() -> Value {
    json!({"depth_in":9.39,"depth_out":11.03,"down":0.0,"head_in":276.1,"head_out":279.9,"hours":15,"left":0.0,"length":3.29,"marker_idx":0,"minutes":20,"pitch_in":-29.9,"pitch_out":-30.9,"right":0.0,"seconds":55,"temperature":25.3,"type":"STANDARD","up":0.0})
}
fn shot_two() -> Value {
    json!({"depth_in":10.0,"depth_out":12.0,"down":0.5,"head_in":30.0,"head_out":35.0,"hours":1,"left":1.0,"length":5.0,"marker_idx":2,"minutes":15,"pitch_in":10.0,"pitch_out":12.0,"right":0.8,"seconds":45,"temperature":20.0,"type":"STANDARD","up":0.4})
}
fn section(name: &str, date: &str) -> Value {
    json!({"date":date,"direction":"IN","name":name,"shots":[shot_two()],"version":2})
}

#[test]
fn valid_shot() {
    let data = shot_one();
    let item: Shot = serde_json::from_value(data.clone()).unwrap();
    assert_eq!(serde_json::to_value(item).unwrap(), data);
}
#[test]
fn invalid_shot_missing_field() {
    let e = serde_json::from_value::<Shot>(json!({"depth_in":10.0,"depth_out":12.0})).unwrap_err();
    assert!(e.to_string().contains("missing field"));
}
#[test]
fn invalid_shot_field_type() {
    let mut data = shot_two();
    data["depth_in"] = json!("invalid");
    let e = serde_json::from_value::<Shot>(data).unwrap_err();
    assert!(e.to_string().contains("Expected numeric or empty value"));
}
#[test]
fn shot_round_trip_json_shot_json_shot() {
    let s: Shot = serde_json::from_value(shot_one()).unwrap();
    let re: Shot = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(s, re);
}
#[test]
fn shot_round_trip_json_json_shot_json() {
    let data: Value = serde_json::from_str(&fixture("shot.json")).unwrap();
    let s: Shot = serde_json::from_value(data.clone()).unwrap();
    assert_eq!(serde_json::to_value(&s).unwrap(), data);
    let out: Value = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(out, data);
}
#[test]
fn valid_section() {
    let data = json!({"date":"2024-12-14 15:20","direction":"IN","name":"EA1","shots":[shot_one()],"version":5});
    let item: Section = serde_json::from_value(data.clone()).unwrap();
    assert_eq!(serde_json::to_value(item).unwrap(), data);
}
#[test]
fn section_round_trip_section_json_section() {
    let s: Section = serde_json::from_value(section("EA1", "2024-12-01 12:03")).unwrap();
    let re: Section = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(s, re);
}
#[test]
fn section_round_trip_json_section_json() {
    let data: Value = serde_json::from_str(&fixture("section.json")).unwrap();
    let s: Section = serde_json::from_value(data.clone()).unwrap();
    assert_eq!(serde_json::to_value(&s).unwrap(), data);
    let out: Value = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(out, data);
}
#[test]
fn valid_dmpfile() {
    let s = section("AA1", "2024-12-01 13:03");
    let data = json!([s.clone(), s.clone(), s]);
    let item: DmpFile = serde_json::from_value(data.clone()).unwrap();
    assert_eq!(serde_json::to_value(item).unwrap(), data);
}
#[test]
fn dmpfile_round_trip_dmpfile_json_dmpfile() {
    let data = json!([
        section("CC2", "2024-12-01 15:34"),
        section("AA1", "2024-12-01 06:32")
    ]);
    let item: DmpFile = serde_json::from_value(data).unwrap();
    let re: DmpFile = serde_json::from_str(&serde_json::to_string(&item).unwrap()).unwrap();
    assert_eq!(item, re);
}
#[test]
fn dmpfile_round_trip_json_shot_json() {
    let data: Value = serde_json::from_str(&fixture("dmpfile.json")).unwrap();
    let s: DmpFile = serde_json::from_value(data.clone()).unwrap();
    assert_eq!(serde_json::to_value(&s).unwrap(), data);
    let out: Value = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(out, data);
}
