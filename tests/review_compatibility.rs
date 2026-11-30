#![cfg(feature = "models")]

//! Source-derived cases beyond the119 inherited assertions. Pinned models.py
//! applies float(v) to depth/length and resolves string enum names. Integer
//! enum inputs follow pinned pydantic-core2.50.1 enum_schema's member values.
use mnemo_lib_rs::{Section, Shot, ShotType, SurveyDirection};
use serde_json::{Value, json};

fn shot() -> Value {
    serde_json::from_str(include_str!("fixtures/shot.json")).unwrap()
}

#[test]
fn explicit_float_fields_accept_surrounding_whitespace_and_still_clamp() {
    for (input, expected) in [
        (" \t12.5\r\n", 12.5),
        ("\x0b-2.5\x0c", 0.0),
        (" +1e2 ", 100.0),
    ] {
        let mut value = shot();
        for field in ["depth_in", "depth_out", "length"] {
            value[field] = json!(input);
        }
        let decoded: Shot = serde_json::from_value(value).unwrap();
        assert_eq!(
            (decoded.depth_in, decoded.depth_out, decoded.length),
            (expected, expected, expected)
        );
    }
    for input in [" \t\r\n", "1 2", "12m"] {
        let mut value = shot();
        value["depth_in"] = json!(input);
        let error = serde_json::from_value::<Shot>(value).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("Expected numeric or empty value")
        );
    }
}

#[test]
fn numeric_shot_types_deserialize_but_serialize_as_upstream_names() {
    for (number, kind, name) in [
        (0, ShotType::Csa, "CSA"),
        (1, ShotType::Csb, "CSB"),
        (2, ShotType::Standard, "STANDARD"),
        (3, ShotType::EndOfSurvey, "END_OF_SURVEY"),
    ] {
        let mut value = shot();
        value["type"] = json!(number);
        let decoded: Shot = serde_json::from_value(value).unwrap();
        assert_eq!(decoded.shot_type, kind);
        assert_eq!(serde_json::to_value(decoded).unwrap()["type"], json!(name));
    }
    for input in [
        json!(-1),
        json!(4),
        json!("2"),
        json!("standard"),
        json!(null),
    ] {
        let mut value = shot();
        value["type"] = input;
        assert!(serde_json::from_value::<Shot>(value).is_err());
    }
}

#[test]
fn numeric_directions_deserialize_but_numeric_strings_are_not_names() {
    for (number, direction, name) in [
        (0, SurveyDirection::In, "IN"),
        (1, SurveyDirection::Out, "OUT"),
    ] {
        let value = json!({"date":"2024-12-14 15:20", "direction":number,
            "name":"EA1", "shots":[shot()], "version":5});
        let decoded: Section = serde_json::from_value(value).unwrap();
        assert_eq!(decoded.direction, direction);
        assert_eq!(
            serde_json::to_value(decoded).unwrap()["direction"],
            json!(name)
        );
    }
    for input in [json!(-1), json!(2), json!("0"), json!("in"), json!(null)] {
        let value = json!({"date":"2024-12-14 15:20", "direction":input,
            "name":"EA1", "shots":[shot()], "version":5});
        assert!(serde_json::from_value::<Section>(value).is_err());
    }
}
