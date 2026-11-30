#![cfg(feature = "models")]

//! Port of tests/test_intbuffer.py at the pinned upstream revision.
use mnemo_lib_rs::{DmpError, IntegerBuffer};
use serde_json::json;

fn data() -> Vec<i64> {
    vec![5, 68, 89, 101, 23, 11, 8, 0, 35, 66, 48, 48]
}
fn buffer() -> IntegerBuffer<'static> {
    IntegerBuffer::new(data())
}

#[test]
fn read_single_element() {
    let mut b = buffer();
    assert_eq!(b.read_one().unwrap(), 5);
    assert_eq!(b.cursor, 1);
}
#[test]
fn read_multiple_elements() {
    let mut b = buffer();
    assert_eq!(b.read(3).unwrap(), [5, 68, 89]);
    assert_eq!(b.cursor, 3);
}
#[test]
fn read_beyond_buffer() {
    assert!(matches!(buffer().read(13), Err(DmpError::Bounds)));
}
#[test]
fn peek_single_element() {
    let b = buffer();
    assert_eq!(b.peek(1).unwrap(), [5]);
    assert_eq!(b.cursor, 0);
}
#[test]
fn peek_multiple_elements() {
    let b = buffer();
    assert_eq!(b.peek(3).unwrap(), [5, 68, 89]);
    assert_eq!(b.cursor, 0);
}
#[test]
fn peek_beyond_buffer() {
    assert!(matches!(buffer().peek(13), Err(DmpError::Bounds)));
}
#[test]
fn seek_within_bounds() {
    let mut b = buffer();
    b.seek(5).unwrap();
    assert_eq!(b.cursor, 5);
}
#[test]
fn seek_out_of_bounds() {
    assert!(matches!(buffer().seek(13), Err(DmpError::Bounds)));
}
#[test]
fn direct_access() {
    let b = buffer();
    assert_eq!(b.get(2).unwrap(), 89);
    assert_eq!(b.get(-1).unwrap(), 48);
}
#[test]
fn reset() {
    let mut b = buffer();
    b.read(4).unwrap();
    b.reset();
    assert_eq!(b.cursor, 0);
}
#[test]
fn len() {
    assert_eq!(buffer().len(), data().len());
}
#[test]
fn empty_buffer() {
    let mut b = IntegerBuffer::new(vec![]);
    assert!(matches!(b.read_one(), Err(DmpError::Bounds)));
    assert!(matches!(b.peek(1), Err(DmpError::Bounds)));
    assert_eq!(b.len(), 0);
}
#[test]
fn invalid_buffer_type() {
    assert!(matches!(
        IntegerBuffer::from_json(&json!("not a list")),
        Err(DmpError::InvalidData(_))
    ));
}
#[test]
fn negative_peek() {
    assert!(matches!(buffer().peek(-3), Err(DmpError::Bounds)));
}
#[test]
fn negative_read() {
    let error = buffer().read(-2).unwrap_err();
    assert!(matches!(error, DmpError::InvalidCount));
    assert!(
        error
            .to_string()
            .contains("Can not fetch 0 or negative items")
    );
}
#[test]
fn read_entire_buffer() {
    let mut b = buffer();
    assert_eq!(b.read(12).unwrap(), data());
    assert_eq!(b.cursor, 12);
}
#[test]
fn cursor_after_direct_access() {
    let b = buffer();
    b.get(2).unwrap();
    assert_eq!(b.cursor, 0);
}
#[test]
fn iteration() {
    let mut b = buffer();
    for n in data() {
        assert_eq!(b.read_one().unwrap(), n);
    }
    assert_eq!(b.cursor, 12);
}
#[test]
fn multiple_resets() {
    let mut b = buffer();
    b.read(5).unwrap();
    b.reset();
    b.read(2).unwrap();
    assert_eq!(b.get(0).unwrap(), 5);
}
#[test]
fn invalid_buffer_type_string() {
    assert!(matches!(
        IntegerBuffer::from_json(&json!("not a list")),
        Err(DmpError::InvalidData(_))
    ));
}
#[test]
fn invalid_buffer_type_mixed_list() {
    assert!(matches!(
        IntegerBuffer::from_json(&json!([1, "two", 3.5, 4])),
        Err(DmpError::InvalidData(_))
    ));
}
