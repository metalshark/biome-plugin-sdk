use serde_json::json;

use super::*;

#[test]
fn minimal_lint_info_uses_defaults() {
    let info: LintInfo =
        serde_json::from_value(json!({ "languageId": "example", "displayName": "Example" }))
            .unwrap();
    assert_eq!(info, LintInfo::new("example", "Example"));
    assert_eq!(info.memory_per_input_byte, 64);
    assert_eq!(info.resolved_format_memory_per_input_byte(), 64);
    let info = info.with_memory_per_input_byte(30);
    assert_eq!(info.resolved_format_memory_per_input_byte(), 30);
    assert_eq!(info.minor, 0);
}

#[test]
fn lint_info_wire_format() {
    let info = LintInfo::new("example", "Example")
        .with_minor(2)
        .with_global_keys(vec![
            GlobalKey::TrailingNewline,
            GlobalKey::FormatWithErrors,
        ])
        .with_memory_per_input_byte(32)
        .with_format_memory_per_input_byte(48)
        .with_languages(vec![
            LanguageInfo::new("example-query", "Example Query")
                .with_file_extensions(vec!["exq".into()])
                .with_file_names(vec!["QUERY".into()]),
        ])
        .with_rules(vec![
            RuleInfo::new(
                "style",
                "useKeywordCase",
                Severity::Warning,
                "0.1.0",
                "Summary.",
            )
            .with_recommended(true)
            .with_fix(FixKind::Safe),
        ]);
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(
        value,
        json!({
            "minor": 2,
            "languageId": "example",
            "displayName": "Example",
            "languages": [{
                "languageId": "example-query",
                "displayName": "Example Query",
                "fileExtensions": ["exq"],
                "fileNames": ["QUERY"]
            }],
            "globalKeys": ["trailingNewline", "formatWithErrors"],
            "rules": [{
                "kind": "lint",
                "group": "style",
                "name": "useKeywordCase",
                "severity": "warning",
                "recommended": true,
                "fix": "safe",
                "version": "0.1.0",
                "summary": "Summary."
            }],
            "memoryPerInputByte": 32,
            "formatMemoryPerInputByte": 48
        })
    );
    assert_eq!(serde_json::from_value::<LintInfo>(value).unwrap(), info);
}

#[test]
fn lint_info_request_wire_format() {
    assert_eq!(
        serde_json::to_value(LintInfoRequest::new(1)).unwrap(),
        json!({ "version": 1 })
    );
}

#[test]
fn rule_kind_defaults_to_lint() {
    let rule: RuleInfo = serde_json::from_value(json!({
        "group": "source",
        "name": "useSortedKeys",
        "severity": "information",
        "version": "0.1.0",
        "summary": "Summary."
    }))
    .unwrap();
    assert_eq!(rule.kind, RuleKind::Lint);

    let assist = rule.with_kind(RuleKind::Assist);
    assert_eq!(serde_json::to_value(&assist).unwrap()["kind"], "assist");
}
