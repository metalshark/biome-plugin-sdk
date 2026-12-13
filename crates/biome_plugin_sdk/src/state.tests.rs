use biome_plugin_types::{Analysis, Diagnostic, LintInfo, Severity, Span};
use dprint_core::configuration::GlobalConfiguration;
use dprint_core::plugins::{
    ConfigChange, FileMatchingInfo, FormatError, PluginInfo, SyncHostFormatRequest,
};

use super::*;
use crate::FixOutcome;

#[derive(Clone, serde::Serialize)]
struct Config;

/// Formats by appending a newline and fails on `bad`. Lints by reporting the
/// path, fails on `fail` and reports nothing for empty text. Fixes by turning
/// every `x` into `y`.
#[derive(Default)]
struct Handler {
    resolutions: usize,
    last_request: Option<LintRequest>,
    syntax_limit: Option<u32>,
}

impl SyncPluginHandler<Config> for Handler {
    fn resolve_config(
        &mut self,
        _config: ConfigKeyMap,
        _global_config: &GlobalConfiguration,
    ) -> PluginResolveConfigurationResult<Config> {
        self.resolutions += 1;
        PluginResolveConfigurationResult {
            file_matching: FileMatchingInfo {
                file_extensions: vec!["test".to_string()],
                file_names: Vec::new(),
                additive: false,
            },
            diagnostics: Vec::new(),
            config: Config,
        }
    }

    fn plugin_info(&mut self) -> PluginInfo {
        PluginInfo {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            config_key: "test".to_string(),
            help_url: String::new(),
            config_schema_url: String::new(),
            update_url: None,
            supports_range_formatting: false,
            skip_stable_format: false,
        }
    }

    fn license_text(&mut self) -> String {
        "MIT".to_string()
    }

    fn check_config_updates(
        &self,
        _message: CheckConfigUpdatesMessage,
    ) -> Result<Vec<ConfigChange>, FormatError> {
        Ok(Vec::new())
    }

    fn format(
        &mut self,
        request: SyncFormatRequest<Config>,
        _format_with_host: impl FnMut(SyncHostFormatRequest) -> FormatResult,
    ) -> FormatResult {
        let text = String::from_utf8(request.file_bytes).unwrap();
        if text == "bad" {
            return Err(FormatError::new("bad input"));
        }
        if text.ends_with('\n') {
            Ok(None)
        } else {
            Ok(Some(format!("{text}\n").into_bytes()))
        }
    }
}

impl LintHandler<Config> for Handler {
    fn lint_info(&mut self, request: &LintInfoRequest) -> LintInfo {
        LintInfo::new("sample", format!("Sample {}", request.version))
    }

    fn lint(
        &mut self,
        request: &LintRequest,
        input: AnalysisInput<'_, Config>,
    ) -> Result<Analysis, String> {
        self.last_request = Some(request.clone());
        match input.text {
            "" => Ok(Analysis::new()),
            "fail" => Err("lint failed".to_string()),
            _ => Ok(Analysis::new()
                .with_has_errors(input.text.starts_with('!'))
                .with_diagnostics(vec![Diagnostic::new(
                    Severity::Warning,
                    vec![Span::plain(input.path.to_string_lossy())],
                )])),
        }
    }

    fn syntax_diagnostics(&mut self, input: AnalysisInput<'_, Config>) -> Result<Analysis, String> {
        self.syntax_limit = SYNTAX_LIMIT.get();
        if input.text == "fail" {
            return Err("syntax failed".into());
        }
        Ok(Analysis::new()
            .with_has_errors(true)
            .with_diagnostics(vec![Diagnostic::new(
                Severity::Error,
                vec![Span::plain("syntax")],
            )]))
    }

    fn fix_all(
        &mut self,
        request: &LintRequest,
        input: AnalysisInput<'_, Config>,
    ) -> Result<FixOutcome, String> {
        let text = input
            .text
            .contains('x')
            .then(|| input.text.replace('x', "y"));
        let analysis = self.lint(request, input)?;
        Ok(FixOutcome { text, analysis })
    }
}

fn state() -> PluginState<Handler, Config> {
    let state = PluginState::new(Handler::default);
    put(&state, br#"{"plugin":{},"global":{}}"#);
    state.register_config(1);
    state
}

/// Writes `bytes` to the shared buffer, as the host does.
fn put(state: &PluginState<Handler, Config>, bytes: &[u8]) {
    let pointer = state.clear_shared_bytes(bytes.len());
    // SAFETY: `clear_shared_bytes` allocated `bytes.len()` bytes at `pointer`.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.cast_mut(), bytes.len()) };
}

/// Reads the `len` bytes a getter left in the shared buffer.
fn read(state: &PluginState<Handler, Config>, len: usize) -> String {
    String::from_utf8(state.shared_bytes.borrow()[..len].to_vec()).unwrap()
}

/// Sends the file path, the request and the text, as the host does before
/// an analysis action.
fn prepare(state: &PluginState<Handler, Config>, request: &str, text: &[u8]) {
    put(state, b"dir\\a.test");
    state.set_file_path();
    put(state, request.as_bytes());
    state.set_lint_request();
    put(state, text);
}

const REQUEST: &str = r#"{"version":1}"#;

#[test]
fn format_follows_dprint() {
    let state = state();
    put(&state, b"a.test");
    state.set_file_path();
    put(&state, b"abc");
    assert_eq!(state.format(1, None), 1);
    let len = state.get_formatted_text();
    assert_eq!(read(&state, len), "abc\n");

    put(&state, b"a.test");
    state.set_file_path();
    put(&state, b"bad");
    assert_eq!(state.format(1, None), 2);
    let len = state.get_error_text();
    assert_eq!(read(&state, len), "bad input");
}

#[test]
fn lint_info_answers_the_requested_version() {
    let state = state();
    put(&state, br#"{"version":1}"#);
    let len = state.get_lint_info();
    let info: LintInfo = serde_json::from_str(&read(&state, len)).unwrap();
    assert_eq!(info.language_id, "sample");
    assert_eq!(info.display_name, "Sample 1");
}

#[test]
fn lint_reports_diagnostics_with_the_path() {
    let state = state();
    prepare(&state, REQUEST, b"abc");
    assert_eq!(state.lint(1), 1);
    let len = state.get_lint_diagnostics();
    let analysis: Analysis = serde_json::from_str(&read(&state, len)).unwrap();
    assert_eq!(analysis.diagnostics.len(), 1);
    assert_eq!(analysis.diagnostics[0].message, [Span::plain("dir/a.test")]);
}

#[test]
fn lint_without_diagnostics_returns_zero_and_clears_earlier_results() {
    let state = state();
    prepare(&state, REQUEST, b"abc");
    assert_eq!(state.lint(1), 1);
    prepare(&state, REQUEST, b"");
    assert_eq!(state.lint(1), 0);
    assert_eq!(state.get_lint_diagnostics(), 0);
}

#[test]
fn a_syntax_only_request_goes_to_syntax_diagnostics() {
    let state = state();
    prepare(&state, r#"{"version":1,"categories":["syntax"]}"#, b"abc");
    assert_eq!(state.lint(1), 1);
    let len = state.get_lint_diagnostics();
    assert!(read(&state, len).contains("syntax"));
}

#[test]
fn biome_syntax_checks_use_the_override_and_keep_parse_status_when_capped() {
    let state = state();
    for limit in [1000, 0] {
        let json = format!(
            r#"{{"version":1,"categories":["syntax"],"actions":false,"maxDiagnostics":{limit}}}"#
        );
        prepare(&state, &json, b"abc");
        assert_eq!(state.lint(1), 1);
        let analysis: Analysis =
            serde_json::from_str(&read(&state, state.get_lint_diagnostics())).unwrap();
        assert!(analysis.has_errors);
        assert_eq!(analysis.diagnostics.len(), usize::from(limit != 0));
        assert!(state.plugin().borrow().last_request.is_none());
        assert_eq!(state.plugin().borrow().syntax_limit, Some(limit));
        assert_eq!(SYNTAX_LIMIT.get(), None);
    }

    prepare(
        &state,
        r#"{"categories":["syntax"],"maxDiagnostics":1}"#,
        b"fail",
    );
    assert_eq!(state.lint(1), 2);
    assert_eq!(SYNTAX_LIMIT.get(), None);
    assert_eq!(state.get_lint_diagnostics(), 0);
}

#[test]
fn an_override_resolves_only_the_effective_config_and_never_replaces_the_base() {
    let state = state();
    for (overridden, resolutions) in [(true, 1), (false, 2), (true, 3), (false, 3)] {
        if overridden {
            put(&state, br#"{"indentWidth":4}"#);
            state.set_override_config();
        }
        put(&state, b"a.test");
        state.set_file_path();
        put(&state, b"abc");
        assert_eq!(state.format(1, None), 1);
        assert_eq!(state.plugin().borrow().resolutions, resolutions);
    }
}

#[test]
fn syntax_options_reach_lint_unchanged() {
    for option in [
        r#""ranges":[{"start":3,"end":4}]"#,
        r#""maxDiagnostics":1,"ranges":[{"start":3,"end":4}]"#,
        r#""skip":["group/rule"]"#,
        r#""only":["group"]"#,
        r#""actions":true"#,
        r#""suppressionReason":"test""#,
        r#""fixMode":"safe""#,
    ] {
        let state = state();
        let json = format!(r#"{{"categories":["syntax"],{option}}}"#);
        prepare(&state, &json, "é !".as_bytes());
        assert_eq!(state.lint(1), 1, "{json}");
        assert_eq!(
            state.plugin().borrow().last_request,
            Some(serde_json::from_str(&json).unwrap())
        );
    }
}

#[test]
fn normalized_paths_reuse_the_utf8_buffer() {
    let state = state();
    let path = "dir/é.test";
    put(&state, path.as_bytes());
    #[cfg(unix)]
    let ptr = state.shared_bytes.borrow().as_ptr();
    state.set_file_path();
    let stored = state.file_path.borrow();
    let actual = stored.as_ref().unwrap().to_str().unwrap();
    assert_eq!(actual, path);
    #[cfg(unix)]
    assert_eq!(actual.as_ptr(), ptr);
}

#[test]
fn errors_become_status_two_with_the_message() {
    let cases: [(&str, &[u8], &str); 5] = [
        (REQUEST, b"fail", "lint failed"),
        ("{", b"abc", "malformed request"),
        (r#"{"version":2}"#, b"abc", "version 2 request"),
        (
            r#"{"version":2,"fixMode":"future"}"#,
            b"abc",
            "version 2 request",
        ),
        (REQUEST, b"\xff", "not valid UTF-8"),
    ];
    for (request, text, expected) in cases {
        let state = state();
        prepare(&state, request, text);
        assert_eq!(state.lint(1), 2, "{expected}");
        let len = state.get_error_text();
        assert!(read(&state, len).contains(expected), "{expected}");
    }
}

#[test]
fn an_action_without_a_request_is_an_error() {
    let state = state();
    put(&state, b"a.test");
    state.set_file_path();
    put(&state, b"abc");
    assert_eq!(state.lint(1), 2);
    let len = state.get_error_text();
    assert!(read(&state, len).contains("set_lint_request"));
}

#[test]
fn fix_all_reports_the_fixed_text_and_its_diagnostics() {
    let state = state();
    prepare(&state, REQUEST, "éxa".as_bytes());
    assert_eq!(state.fix_all(1), 1);
    let len = state.get_fixed_text();
    let fixed = read(&state, len);
    assert_eq!(fixed, "éya");
    assert_ne!(state.get_lint_diagnostics(), 0);

    prepare(&state, REQUEST, fixed.as_bytes());
    assert_eq!(state.fix_all(1), 0);
    assert_eq!(state.get_fixed_text(), 0);
    assert_ne!(state.get_lint_diagnostics(), 0);
}

#[test]
fn exports_cap_unfiltered_results_without_losing_fixes_or_parse_status() {
    let state = state();
    let request = r#"{"version":1,"maxDiagnostics":0}"#;
    prepare(&state, REQUEST, b"x");
    assert_eq!(state.lint(1), 1);
    prepare(&state, request, b"x");
    assert_eq!(state.lint(1), 0);
    assert_eq!(state.get_lint_diagnostics(), 0);

    let scoped = r#"{"categories":["syntax"],"ranges":[{"start":0,"end":1}],"maxDiagnostics":0}"#;
    prepare(&state, scoped, b"!");
    assert_eq!(state.lint(1), 1);
    let analysis: Analysis =
        serde_json::from_str(&read(&state, state.get_lint_diagnostics())).unwrap();
    assert!(analysis.has_errors);
    assert!(analysis.diagnostics.is_empty());

    for (text, expected) in [("éx", 1), ("éy", 0)] {
        prepare(&state, request, text.as_bytes());
        assert_eq!(state.fix_all(1), expected);
        let fixed = read(&state, state.get_fixed_text());
        assert_eq!(fixed, if expected == 1 { "éy" } else { "" });
        let analysis: Analysis =
            serde_json::from_str(&read(&state, state.get_lint_diagnostics())).unwrap();
        assert_eq!(analysis, Analysis::new());
    }
}

#[test]
fn failed_fix_discards_unread_results_and_recovery_clears_the_error() {
    let state = state();
    prepare(&state, REQUEST, b"x");
    assert_eq!(state.fix_all(1), 1);
    prepare(&state, REQUEST, b"fail");
    assert_eq!(state.fix_all(1), 2);
    assert_eq!(state.get_fixed_text(), 0);
    assert_eq!(state.get_lint_diagnostics(), 0);
    assert!(state.error_text.borrow().is_some());
    prepare(&state, "{}", b"x");
    assert_eq!(state.fix_all(1), 1);
    assert!(state.error_text.borrow().is_none());
}

#[test]
fn an_unimplemented_capability_is_an_error() {
    let state = state();
    prepare(&state, REQUEST, b"abc");
    assert_eq!(state.debug(DebugKind::Tree, 1), 2);
    let len = state.get_error_text();
    assert!(read(&state, len).contains("debug_tree"));
    assert_eq!(state.get_debug_text(), 0);
}

#[test]
fn config_issues_default_to_none() {
    let state = state();
    let len = state.get_config_issues(1);
    assert_eq!(read(&state, len), "[]");
}

#[test]
fn an_unregistered_configuration_is_an_error() {
    let state = state();
    prepare(&state, REQUEST, b"abc");
    assert_eq!(state.lint(2), 2);
    let len = state.get_error_text();
    assert!(read(&state, len).contains("configuration 2 is not registered"));
    assert_eq!(state.get_config_issues(2), 0);
}

#[test]
fn formatting_and_analysis_share_the_cached_config_until_replaced_or_released() {
    let state = state();
    put(&state, b"a.test");
    state.set_file_path();
    put(&state, b"abc");
    assert_eq!(state.format(1, None), 1);
    prepare(&state, REQUEST, b"abc");
    assert_eq!(state.lint(1), 1);
    assert_eq!(state.plugin().borrow().resolutions, 1);

    put(&state, br#"{"plugin":{},"global":{}}"#);
    state.register_config(1);
    state.get_config_issues(1);
    assert_eq!(state.plugin().borrow().resolutions, 2);

    state.release_config(1);
    prepare(&state, REQUEST, b"abc");
    assert_eq!(state.lint(1), 2);
    assert_eq!(state.get_config_issues(1), 0);
}

#[test]
fn debug_actions_share_one_getter_and_other_capabilities_emit_none() {
    struct Stub;
    impl Stub {
        fn get_debug_text(&self) -> usize {
            42
        }
    }

    // Any extra getter here would cause a duplicate definition.
    crate::generate_plugin_code!(@debug_getter Stub;);
    crate::generate_plugin_code!(@debug_getter Stub; fix_all config_issues);
    crate::generate_plugin_code!(@debug_getter Stub; fix_all debug_formatter_ir debug_tree);
    assert_eq!(get_debug_text(), 42);
}

#[test]
fn config_ids_survive_out_of_order_inserts_replacements_and_removals() {
    let mut configs = ConfigIdMap::new();
    let id = FormatConfigId::from_raw;
    for key in [7, 1000, 3, 5, 1] {
        configs.insert(id(key), key);
    }
    configs.insert(id(5), 99);
    configs.remove(id(7));
    configs.remove(id(4));
    assert_eq!(configs.get(id(5)), Some(&99));
    assert_eq!(configs.get(id(7)), None);
    for key in [1, 3, 1000] {
        assert_eq!(configs.get(id(key)), Some(&key));
    }
    configs.remove(id(5));
    assert_eq!(configs.get(id(5)), None);
}

#[test]
fn utf8_across_block_boundaries_is_validated_before_analysis() {
    let state = state();
    for n in [63, 127, 4095] {
        let mut text = "a".repeat(n).into_bytes();
        text.extend_from_slice("😀".as_bytes());
        prepare(&state, REQUEST, &text);
        assert_eq!(state.lint(1), 1);
        text.pop();
        prepare(&state, REQUEST, &text);
        assert_eq!(state.lint(1), 2);
        assert_eq!(state.get_lint_diagnostics(), 0);
        assert!(read(&state, state.get_error_text()).contains("not valid UTF-8"));
    }
}

#[test]
fn registration_reuses_small_buffers_and_clears_old_bytes() {
    let state = state();
    let ptr = state.get_shared_bytes_ptr();
    let len = state.get_resolved_config(1);
    assert_eq!(state.get_shared_bytes_ptr(), ptr);
    assert_eq!(read(&state, len), "null");
    assert_eq!(state.clear_shared_bytes(8), ptr);
    assert_eq!(&*state.shared_bytes.borrow(), &[0; 8]);

    put(&state, &vec![b'x'; 65536]);
    let len = state.get_resolved_config(1);
    assert_eq!(read(&state, len), "null");
    assert!(state.shared_bytes.borrow().capacity() < 65536);
}

#[test]
fn replacing_one_registration_keeps_other_resolutions() {
    let state = state();
    let register = |id| {
        put(&state, br#"{"plugin":{},"global":{}}"#);
        state.register_config(id);
    };
    register(2);
    assert!(state.plugin.get().is_none());
    state.get_resolved_config(1);
    state.get_config_diagnostics(2);
    register(1);
    state.get_config_file_matching(2);
    assert_eq!(state.plugin().borrow().resolutions, 2);
    state.get_config_issues(1);
    assert_eq!(state.plugin().borrow().resolutions, 3);
    state.release_config(1);
    assert_eq!(state.get_config_issues(1), 0);
    prepare(&state, REQUEST, "é".as_bytes());
    assert_eq!(state.lint(2), 1);
    assert_eq!(state.plugin().borrow().resolutions, 3);
}
