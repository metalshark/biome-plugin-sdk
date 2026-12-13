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

fn format(text: &str, range: Option<std::ops::Range<usize>>) -> Option<Vec<u8>> {
    let request = SyncFormatRequest {
        file_path: Path::new("example.sdk"),
        file_bytes: text.as_bytes().to_vec(),
        config_id: FormatConfigId::from_raw(1),
        config: &Configuration {},
        range,
        token: &NullCancellationToken,
    };
    SdkGuest.format(request, |_| unreachable!()).unwrap()
}

#[test]
fn a_range_request_never_reformats_the_whole_file() {
    assert!(!SdkGuest.plugin_info().supports_range_formatting);
    assert_eq!(format("hello", Some(0..2)), None);
}

#[test]
fn formatter_ir_preserves_all_bytes_before_the_final_line_break() {
    for text in ["é  ", "abc\t", "abc\n\n", "abc\r\n", "abc\n", ""] {
        let bytes = format(text, None).unwrap_or_else(|| text.as_bytes().to_vec());
        let formatted = std::str::from_utf8(&bytes).unwrap();
        let body = formatted.strip_suffix('\n').unwrap();
        let ir = SdkGuest.debug_formatter_ir(input(text)).unwrap();
        assert_eq!(ir, format!("[{body:?}, hard_line_break]"));
        assert_eq!(format(formatted, None), None);
        assert_eq!(SdkGuest.debug_formatter_ir(input(formatted)).unwrap(), ir);
    }
}

#[test]
fn recommended_rule_runs_by_default() {
    let info = SdkGuest.lint_info(&LintInfoRequest::new(LINT_VERSION));
    let rule = &info.rules[0];
    assert!(rule.recommended);
    let result = SdkGuest
        .lint(&LintRequest::default(), input("thing"))
        .unwrap();
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category.as_deref(),
        Some(format!("lint/{}/{}", rule.group, rule.name).as_str())
    );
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

#[test]
fn syntax_ranges_filter_before_the_budget_and_preserve_parse_status() {
    let text = "!é\n!b\n";
    let request = LintRequest::new(LINT_VERSION)
        .with_categories(vec![AnalysisCategory::Syntax])
        .with_ranges(vec![ByteRange::new(4, 5).unwrap()])
        .with_max_diagnostics(1);
    let result = SdkGuest.lint(&request, input(text)).unwrap();
    assert!(result.has_errors);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].range, ByteRange::new(4, 5));
    let capped = SdkGuest
        .lint(&request.with_max_diagnostics(0), input(text))
        .unwrap();
    assert!(capped.has_errors);
    assert!(capped.diagnostics.is_empty());
}

#[test]
fn a_cursor_touches_both_token_edges_but_adjacent_selections_do_not() {
    for (start, end, expected) in [
        (3, 3, 1),
        (5, 5, 1),
        (8, 8, 1),
        (0, 3, 0),
        (8, 9, 0),
        (9, 9, 0),
    ] {
        let request =
            LintRequest::new(LINT_VERSION).with_ranges(vec![ByteRange::new(start, end).unwrap()]);
        let result = SdkGuest.lint(&request, input("é thing\n")).unwrap();
        assert_eq!(result.diagnostics.len(), expected, "{start}..{end}");
    }
}

#[test]
fn unknown_options_reach_both_hosts_and_clear_on_reconfiguration() {
    use dprint_core::configuration::{ConfigKeyMap, GlobalConfiguration};
    let global = GlobalConfiguration::default();
    let mut raw = ConfigKeyMap::new();
    raw.insert("typo".into(), true.into());
    let resolved = SdkGuest.resolve_config(raw.clone(), &global);
    assert_eq!(resolved.diagnostics.len(), 1);
    assert_eq!(resolved.diagnostics[0].property_name, "typo");
    let issues = SdkGuest.config_issues(&raw, &global, &resolved.config);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].path, ["typo"]);
    assert_eq!(issues[0].severity, biome_plugin_sdk::types::Severity::Error);
    raw.clear();
    let valid = SdkGuest.resolve_config(raw.clone(), &global);
    assert!(valid.diagnostics.is_empty());
    assert!(
        SdkGuest
            .config_issues(&raw, &global, &valid.config)
            .is_empty()
    );
}

#[test]
fn many_selections_match_linear_filtering_in_diagnostic_order() {
    let text = "!é thing\n".repeat(24);
    let request = LintRequest::new(LINT_VERSION);
    let all = SdkGuest.lint(&request, input(&text)).unwrap();
    let ranges: Vec<_> = (0..24)
        .map(|line| {
            let (a, b) = [(0, 1), (1, 4), (4, 4), (5, 6), (9, 9), (3, 4)][line % 6];
            let offset = line as u32 * 10;
            ByteRange::new(offset + a, offset + b).unwrap()
        })
        .collect();
    // Splitting a nonempty range preserves its coverage and adds a touching pair.
    let mut adjacent = ranges.clone();
    adjacent.splice(
        1..2,
        [
            ByteRange::new(11, 13).unwrap(),
            ByteRange::new(13, 14).unwrap(),
        ],
    );
    let mut expected = all;
    expected.diagnostics.retain(|d| {
        let span = d.range.unwrap();
        ranges.iter().any(|r| {
            if r.start() == r.end() {
                (span.start()..=span.end()).contains(&r.start())
            } else {
                r.start() < span.end() && span.start() < r.end()
            }
        })
    });
    let mut rotated = ranges.clone();
    rotated.rotate_left(7);
    for selection in [
        ranges.clone(),
        adjacent,
        rotated,
        ranges.iter().copied().rev().collect(),
        ranges.repeat(2),
    ] {
        let scoped = request.clone().with_ranges(selection);
        assert_eq!(SdkGuest.lint(&scoped, input(&text)).unwrap(), expected);
        let skipped = scoped.with_skip(vec!["style".into()]);
        assert!(
            SdkGuest
                .lint(&skipped, input(&text))
                .unwrap()
                .diagnostics
                .iter()
                .all(|d| d.category.as_deref() == Some("parse"))
        );
    }
}

#[test]
fn syntax_skips_clean_lines_and_ignores_mid_line_bangs() {
    let request = LintRequest::new(LINT_VERSION);
    let mut text = "é\r\n".repeat(1024);
    text.push_str("é!!\r\n");
    assert!(!SdkGuest.lint(&request, input(&text)).unwrap().has_errors);
    assert_eq!(format(&text, None), None);
    let start = text.len() as u32;
    text.push_str("!é\n!");
    let result = SdkGuest.lint(&request, input(&text)).unwrap();
    assert!(result.has_errors);
    assert_eq!(result.diagnostics.len(), 2);
    assert_eq!(
        result.diagnostics[0].range,
        ByteRange::new(start, start + 1)
    );
    assert_eq!(
        result.diagnostics[1].range,
        ByteRange::new(start + 4, start + 5)
    );
}

#[test]
fn unordered_selections_keep_matches_before_and_after_sorting() {
    let mut ranges = (2..12)
        .map(|i| ByteRange::new(i, i).unwrap())
        .collect::<Vec<_>>();
    ranges.rotate_left(3);
    let request = LintRequest::new(LINT_VERSION).with_ranges(ranges);
    let text = "éthing thing thing";
    let result = SdkGuest.lint(&request, input(text)).unwrap();
    assert_eq!(result.diagnostics.len(), 2);
    assert_eq!(result.diagnostics[0].range, ByteRange::new(2, 7));
    assert_eq!(result.diagnostics[1].range, ByteRange::new(8, 13));
    let capped = request.with_max_diagnostics(1);
    let first = SdkGuest.lint(&capped, input(text)).unwrap();
    assert_eq!(first.diagnostics, result.diagnostics[..1]);
}
