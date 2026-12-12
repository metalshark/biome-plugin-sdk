use serde_json::json;

use super::*;

#[test]
fn config_issue_wire_format() {
    let issue = ConfigIssue::new(
        vec!["linter".into(), "rulez".into()],
        Severity::Error,
        "Unknown key.",
    )
    .with_hint("Did you mean `rules`?")
    .with_known_keys(vec!["rules".into()]);
    let value = serde_json::to_value(&issue).unwrap();
    assert_eq!(
        value,
        json!({
            "path": ["linter", "rulez"],
            "severity": "error",
            "message": "Unknown key.",
            "hint": "Did you mean `rules`?",
            "knownKeys": ["rules"]
        })
    );
    assert_eq!(serde_json::from_value::<ConfigIssue>(value).unwrap(), issue);
}

#[test]
fn path_defaults_to_the_root() {
    let issue: ConfigIssue =
        serde_json::from_value(json!({ "severity": "warning", "message": "m" })).unwrap();
    assert!(issue.path.is_empty());
}
