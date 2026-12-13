use serde_json::json;

use super::*;

#[test]
fn minimal_diagnostic_omits_empty_fields() {
    let diagnostic = Diagnostic::new(Severity::Warning, vec![Span::plain("message")]);
    assert_eq!(
        serde_json::to_value(&diagnostic).unwrap(),
        json!({ "severity": "warning", "message": [{ "text": "message" }] })
    );
}

#[test]
fn compact_spans_preserve_old_payloads_and_non_default_styles() {
    let old = json!({ "text": "é", "style": "plain" });
    let span: Span = serde_json::from_value(old).unwrap();
    assert_eq!(span, Span::plain("é"));
    let compact = serde_json::to_value(&span).unwrap();
    assert_eq!(compact, json!({ "text": "é" }));
    assert_eq!(serde_json::from_value::<Span>(compact).unwrap(), span);

    for styled in [Span::code("é"), Span::emphasis("é")] {
        let value = serde_json::to_value(&styled).unwrap();
        assert_eq!(serde_json::from_value::<Span>(value).unwrap(), styled);
    }
}

#[test]
fn severity_orders_from_hint_to_fatal() {
    assert!(Severity::Hint < Severity::Information);
    assert!(Severity::Information < Severity::Warning);
    assert!(Severity::Warning < Severity::Error);
    assert!(Severity::Error < Severity::Fatal);
}

#[test]
fn full_diagnostic_round_trips() {
    let range = ByteRange::new(0, 3).unwrap();
    let edit = TextEdit::new(range, "end");
    let diagnostic = Diagnostic::new(Severity::Error, vec![Span::code("ned")])
        .with_category("lint/style/useKeywordCase")
        .with_range(range)
        .with_tags(vec![Tag::Fixable])
        .with_advices(vec![
            Advice::Log(LogAdvice::new(LogCategory::Info, vec![Span::plain("info")])),
            Advice::Group(GroupAdvice::new(
                vec![Span::emphasis("title")],
                vec![LeafAdvice::Frame(FrameAdvice::new(range))],
            )),
        ])
        .with_actions(vec![
            Action::new(
                ActionCategory::new("quickFix"),
                Applicability::Always,
                vec![Span::plain("Use end.")],
                vec![edit],
            )
            .with_rule("style/useKeywordCase"),
        ])
        .with_link("https://example.com/rule")
        .with_extra(json!({ "any": 1 }));

    let value = serde_json::to_value(&diagnostic).unwrap();
    assert_eq!(value["advices"][0]["kind"], "log");
    assert_eq!(value["advices"][0]["category"], "info");
    assert_eq!(value["advices"][1]["kind"], "group");
    assert_eq!(value["advices"][1]["advices"][0]["kind"], "frame");
    assert_eq!(
        value["actions"][0]["category"],
        json!({ "kind": "quickFix" })
    );
    assert_eq!(value["actions"][0]["applicability"], "always");
    assert_eq!(
        serde_json::from_value::<Diagnostic>(value).unwrap(),
        diagnostic
    );
}

#[test]
fn group_rejects_nested_group() {
    let nested = json!({
        "kind": "group",
        "title": [],
        "advices": [{ "kind": "group", "title": [], "advices": [] }]
    });
    assert!(serde_json::from_value::<Advice>(nested).is_err());
}

#[test]
fn unknown_fields_are_ignored() {
    let analysis: Analysis = serde_json::from_value(json!({
        "diagnostics": [{ "severity": "hint", "message": [], "future": true }],
        "hasErrors": true,
        "future": 1
    }))
    .unwrap();
    assert!(analysis.has_errors);
    assert_eq!(analysis.diagnostics.len(), 1);
}

#[test]
fn unknown_enum_value_is_an_error() {
    assert!(serde_json::from_value::<Severity>(json!("critical")).is_err());
    assert!(serde_json::from_value::<Advice>(json!({ "kind": "video" })).is_err());
}

#[test]
fn leaf_advice_converts_to_advice() {
    let leaf = LeafAdvice::Command(CommandAdvice::new("biome check"));
    assert_eq!(
        Advice::from(leaf),
        Advice::Command(CommandAdvice::new("biome check"))
    );
}
