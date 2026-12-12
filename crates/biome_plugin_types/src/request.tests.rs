use serde_json::json;

use super::*;

#[test]
fn lint_request_wire_format() {
    let request = LintRequest::new(1)
        .with_categories(vec![AnalysisCategory::Syntax, AnalysisCategory::Lint])
        .with_only(vec!["style".into()])
        .with_actions(true)
        .with_ranges(vec![ByteRange::new(0, 10).unwrap()])
        .with_fix_mode(FixMode::SafeAndUnsafe)
        .with_max_diagnostics(20);
    let value = serde_json::to_value(&request).unwrap();
    assert_eq!(
        value,
        json!({
            "version": 1,
            "categories": ["syntax", "lint"],
            "only": ["style"],
            "actions": true,
            "ranges": [{ "start": 0, "end": 10 }],
            "fixMode": "safeAndUnsafe",
            "maxDiagnostics": 20
        })
    );
    assert_eq!(
        serde_json::from_value::<LintRequest>(value).unwrap(),
        request
    );
}

#[test]
fn empty_request_parses() {
    let request: LintRequest = serde_json::from_value(json!({})).unwrap();
    assert_eq!(request.version, None);
    assert!(!request.actions);
    assert_eq!(request.max_diagnostics, None);
}

#[test]
fn peek_version() {
    assert_eq!(
        LintRequest::peek_version(br#"{ "version": 2, "fixMode": "future" }"#),
        Some(2)
    );
    assert_eq!(LintRequest::peek_version(br#"{ "fixMode": "safe" }"#), None);
    assert_eq!(LintRequest::peek_version(br#"{ "version": "1" }"#), None);
    assert_eq!(LintRequest::peek_version(b"not json"), None);
}
