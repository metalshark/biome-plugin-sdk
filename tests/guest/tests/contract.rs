use std::path::Path;

use biome_plugin_sdk::types::{
    AnalysisCategory, ByteRange, FixKind, FixMode, LintInfoRequest, LintRequest,
};
use biome_plugin_sdk::{AnalysisInput, LINT_VERSION, LintHandler};
use dprint_core::plugins::{
    FormatConfigId, NullCancellationToken, SyncFormatRequest, SyncPluginHandler,
};
use sdk_guest::{Configuration, SdkGuest};

fn input(text: &str) -> AnalysisInput<'_, Configuration> {
    AnalysisInput {
        path: Path::new("example.sdk"),
        text,
        config: &Configuration {},
        token: &NullCancellationToken,
    }
}

#[test]
fn a_range_request_never_reformats_the_whole_file() {
    let request = SyncFormatRequest {
        file_path: Path::new("example.sdk"),
        file_bytes: b"hello".to_vec(),
        config_id: FormatConfigId::from_raw(1),
        config: &Configuration {},
        range: Some(0..2),
        token: &NullCancellationToken,
    };
    assert!(!SdkGuest.plugin_info().supports_range_formatting);
    assert_eq!(SdkGuest.format(request, |_| unreachable!()).unwrap(), None);
}

#[test]
fn lint_and_fix_respect_the_same_rule_selection() {
    let request = LintRequest::new(LINT_VERSION);
    for excluded in [
        request
            .clone()
            .with_categories(vec![AnalysisCategory::Syntax]),
        request.clone().with_only(vec!["other".into()]),
        request
            .with_only(vec!["style".into()])
            .with_skip(vec!["style/noThing".into()]),
    ] {
        let result = SdkGuest.fix_all(&excluded, input("thing")).unwrap();
        assert_eq!(result.text, None);
        assert!(result.analysis.diagnostics.is_empty());
    }
}

#[test]
fn fixes_use_byte_offsets_and_report_against_the_final_text() {
    let request = LintRequest::new(LINT_VERSION);
    let text = "é thing\n!";
    let before = SdkGuest.lint(&request, input(text)).unwrap();
    let rule = before
        .diagnostics
        .iter()
        .find(|d| d.category.as_deref() == Some("lint/style/noThing"))
        .unwrap();
    assert_eq!(rule.range, ByteRange::new(3, 8));

    let fixed = SdkGuest.fix_all(&request, input(text)).unwrap();
    let after = fixed.text.unwrap();
    assert_eq!(after, "é item\n!");
    assert_eq!(fixed.analysis.diagnostics[0].range, ByteRange::new(8, 9));
    assert!(fixed.analysis.has_errors);
    assert_eq!(
        SdkGuest.fix_all(&request, input(&after)).unwrap().text,
        None
    );
}

#[test]
fn a_reporting_limit_does_not_limit_fixes_or_hide_parse_failure() {
    let request = LintRequest::new(LINT_VERSION).with_max_diagnostics(0);
    let result = SdkGuest.fix_all(&request, input("thing thing\n!")).unwrap();
    assert_eq!(result.text.as_deref(), Some("item item\n!"));
    assert!(result.analysis.diagnostics.is_empty());
    assert!(result.analysis.has_errors);
}

#[test]
fn a_safe_fix_is_never_applied_as_a_suppression() {
    let info = SdkGuest.lint_info(&LintInfoRequest::new(LINT_VERSION));
    assert_eq!(info.rules[0].fix, FixKind::Safe);
    let request = LintRequest::new(LINT_VERSION).with_fix_mode(FixMode::Suppressions);
    let result = SdkGuest.fix_all(&request, input("thing")).unwrap();
    assert_eq!(result.text, None);
    assert_eq!(result.analysis.diagnostics.len(), 1);
}

#[test]
fn scoped_lint_does_not_authorize_a_whole_file_fix() {
    let request = LintRequest::new(LINT_VERSION).with_ranges(vec![ByteRange::new(6, 11).unwrap()]);
    let result = SdkGuest.fix_all(&request, input("thing thing")).unwrap();
    assert_eq!(result.text, None);
    assert_eq!(result.analysis.diagnostics.len(), 1);
    assert_eq!(result.analysis.diagnostics[0].range, ByteRange::new(6, 11));
}

#[test]
fn lint_only_keeps_parse_status_without_reporting_syntax() {
    let request = LintRequest::new(LINT_VERSION).with_categories(vec![AnalysisCategory::Lint]);
    let result = SdkGuest.lint(&request, input("! thing")).unwrap();
    assert!(result.has_errors);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category.as_deref(),
        Some("lint/style/noThing")
    );
}

#[test]
fn cancelled_requests_return_errors_before_editing() {
    #[derive(Debug)]
    struct Cancelled;
    impl dprint_core::plugins::CancellationToken for Cancelled {
        fn is_cancelled(&self) -> bool {
            true
        }
    }
    let request = LintRequest::new(LINT_VERSION);
    let cancelled = || AnalysisInput {
        token: &Cancelled,
        ..input("thing")
    };
    assert!(SdkGuest.lint(&request, cancelled()).is_err());
    assert!(SdkGuest.fix_all(&request, cancelled()).is_err());
}
