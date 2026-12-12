use serde_json::json;

use super::*;

#[test]
fn new_rejects_start_after_end() {
    assert_eq!(ByteRange::new(3, 2), None);
    assert!(ByteRange::new(2, 2).is_some());
}

#[test]
fn text_edit_wire_format() {
    let edit = TextEdit::new(ByteRange::new(1, 4).unwrap(), "abc");
    let value = serde_json::to_value(&edit).unwrap();
    assert_eq!(
        value,
        json!({ "range": { "start": 1, "end": 4 }, "replacement": "abc" })
    );
    assert_eq!(serde_json::from_value::<TextEdit>(value).unwrap(), edit);
}

#[test]
fn deserialize_rejects_start_after_end() {
    assert!(serde_json::from_value::<ByteRange>(json!({ "start": 5, "end": 2 })).is_err());
    assert_eq!(
        serde_json::from_value::<ByteRange>(json!({ "start": 2, "end": 5 })).unwrap(),
        ByteRange::new(2, 5).unwrap()
    );
}
