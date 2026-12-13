//! A language plugin for `.sdk` files, built with `biome_plugin_sdk`.
//!
//! Formatting appends a final newline. The rule `style/noThing` reports every
//! `thing`. In this toy language `item` means the same thing, so replacing it
//! is safe. Fixes are whole-file only. A line starting with `!`
//! is a syntax error. Both hosts reject unknown options.

use biome_plugin_sdk::types::{
    Analysis, AnalysisCategory, ByteRange, ConfigIssue, Diagnostic, FixKind, FixMode, LintInfo,
    LintInfoRequest, LintRequest, RuleInfo, Severity, Span,
};
use biome_plugin_sdk::{AnalysisInput, FixOutcome, LintHandler};
use dprint_core::configuration::{
    ConfigKeyMap, GlobalConfiguration, get_unknown_property_diagnostics,
};
use dprint_core::plugins::{
    CheckConfigUpdatesMessage, ConfigChange, FileMatchingInfo, FormatError, FormatResult,
    PluginInfo, PluginResolveConfigurationResult, SyncFormatRequest, SyncHostFormatRequest,
    SyncPluginHandler,
};

#[derive(Clone, serde::Serialize)]
pub struct Configuration {}

#[derive(Default)]
pub struct SdkGuest;

impl SyncPluginHandler<Configuration> for SdkGuest {
    fn resolve_config(
        &mut self,
        config: ConfigKeyMap,
        _global_config: &GlobalConfiguration,
    ) -> PluginResolveConfigurationResult<Configuration> {
        PluginResolveConfigurationResult {
            file_matching: FileMatchingInfo {
                file_extensions: vec!["sdk".to_string()],
                file_names: Vec::new(),
                additive: false,
            },
            diagnostics: get_unknown_property_diagnostics(config),
            config: Configuration {},
        }
    }

    fn plugin_info(&mut self) -> PluginInfo {
        PluginInfo {
            name: "sdk-guest".to_string(),
            version: "0.0.0".to_string(),
            config_key: "sdk".to_string(),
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
        request: SyncFormatRequest<Configuration>,
        _format_with_host: impl FnMut(SyncHostFormatRequest) -> FormatResult,
    ) -> FormatResult {
        if request.range.is_some() {
            return Ok(None);
        }
        if request.token.is_cancelled() {
            return Err(FormatError::new("formatting cancelled"));
        }
        let text = String::from_utf8(request.file_bytes)?;
        if syntax(&text).next().is_some() {
            return Err(FormatError::new("a line starts with `!`"));
        }
        Ok((!text.ends_with('\n')).then(|| format!("{text}\n").into_bytes()))
    }
}

impl LintHandler<Configuration> for SdkGuest {
    fn lint_info(&mut self, _request: &LintInfoRequest) -> LintInfo {
        LintInfo::new("sdk", "SDK guest").with_rules(vec![
            RuleInfo::new(
                "style",
                "noThing",
                Severity::Warning,
                "0.0.0",
                "Disallows `thing`.",
            )
            .with_recommended(true)
            .with_fix(FixKind::Safe),
        ])
    }

    fn lint(
        &mut self,
        request: &LintRequest,
        input: AnalysisInput<'_, Configuration>,
    ) -> Result<Analysis, String> {
        if input.token.is_cancelled() {
            return Err("lint cancelled".into());
        }
        let limit = request.max_diagnostics.map_or(usize::MAX, |n| n as usize);
        let mut in_scope = range_filter(&request.ranges);
        let mut diagnostics = Vec::new();
        // Filtering diagnostics must preserve the parse status.
        let mut errors = syntax(input.text).peekable();
        let has_errors = errors.peek().is_some();
        if wants(request, AnalysisCategory::Syntax) {
            diagnostics.extend(
                errors
                    .filter(|r| in_scope(*r))
                    .take(limit)
                    .map(syntax_error),
            );
        }
        if rule_selected(request) {
            let matches = input
                .text
                .match_indices("thing")
                .filter_map(|(start, word)| {
                    let range = ByteRange::new(start as u32, (start + word.len()) as u32)?;
                    in_scope(range).then_some(range)
                });
            for range in matches.take(limit - diagnostics.len()) {
                diagnostics.push(
                    Diagnostic::new(Severity::Warning, vec![Span::plain("Use `item`.")])
                        .with_category("lint/style/noThing")
                        .with_range(range),
                );
            }
        }
        Ok(Analysis::new()
            .with_diagnostics(diagnostics)
            .with_has_errors(has_errors))
    }

    fn fix_all(
        &mut self,
        request: &LintRequest,
        input: AnalysisInput<'_, Configuration>,
    ) -> Result<FixOutcome, String> {
        if input.token.is_cancelled() {
            return Err("fixes cancelled".into());
        }
        // This example cannot map selected ranges through length-changing edits.
        if !rule_selected(request)
            || !request.ranges.is_empty()
            || request.fix_mode == Some(FixMode::Suppressions)
            || !input.text.contains("thing")
        {
            return Ok(FixOutcome {
                text: None,
                analysis: self.lint(request, input)?,
            });
        }
        let fixed = input.text.replace("thing", "item");
        let analysis = self.lint(
            request,
            AnalysisInput {
                text: &fixed,
                ..input
            },
        )?;
        Ok(FixOutcome {
            text: Some(fixed),
            analysis,
        })
    }

    fn debug_tree(&mut self, input: AnalysisInput<'_, Configuration>) -> Result<String, String> {
        Ok(format!("Root@0..{}", input.text.len()))
    }

    fn debug_formatter_ir(
        &mut self,
        input: AnalysisInput<'_, Configuration>,
    ) -> Result<String, String> {
        let body = input.text.strip_suffix('\n').unwrap_or(input.text);
        Ok(format!("[{body:?}, hard_line_break]"))
    }

    fn config_issues(
        &mut self,
        raw: &ConfigKeyMap,
        _global: &GlobalConfiguration,
        _config: &Configuration,
    ) -> Vec<ConfigIssue> {
        raw.keys()
            .map(|key| ConfigIssue::new(vec![key.clone()], Severity::Error, "Unknown option."))
            .collect()
    }
}

fn wants(request: &LintRequest, category: AnalysisCategory) -> bool {
    request.categories.is_empty() || request.categories.contains(&category)
}

fn rule_selected(request: &LintRequest) -> bool {
    let selects = |name: &String| matches!(name.as_str(), "style" | "style/noThing");
    wants(request, AnalysisCategory::Lint)
        && (request.only.is_empty() || request.only.iter().any(selects))
        && !request.skip.iter().any(selects)
}

// Borrow ordered selections. Sort a private copy only for large out-of-order requests.
fn range_filter(ranges: &[ByteRange]) -> impl FnMut(ByteRange) -> bool + '_ {
    use std::borrow::Cow;
    use std::cmp::Ordering::{Equal, Greater, Less};
    use std::collections::BinaryHeap;

    let large = ranges.len() > 8;
    let mut ranges = Cow::Borrowed(ranges);
    let disjoint = |rs: &[ByteRange]| rs.windows(2).all(|w| w[0].end() <= w[1].start());
    let mut sorted_disjoint = large && disjoint(&ranges);
    let mut unordered = large && !sorted_disjoint && !ranges.is_sorted();
    let mut seen = false;
    move |span| {
        if ranges.is_empty() {
            return true;
        }
        // A single candidate costs one scan. Only sort for repeated queries.
        if unordered && seen {
            let mut ordered = ranges.to_vec();
            if ordered.iter().rev().is_sorted() {
                ordered.reverse();
            } else {
                // In-place heapsort keeps the example Wasm small.
                ordered = BinaryHeap::from(ordered).into_sorted_vec();
            }
            sorted_disjoint = disjoint(&ordered);
            ranges = Cow::Owned(ordered);
            unordered = false;
        }
        seen = true;
        let compare = |r: &ByteRange| {
            // Cursors include both token edges. Nonempty selections need overlapping bytes.
            let cursor = r.start() == r.end();
            if r.end() < span.start() || (!cursor && r.end() == span.start()) {
                Less
            } else if r.start() > span.end() || (!cursor && r.start() == span.end()) {
                Greater
            } else {
                Equal
            }
        };
        if sorted_disjoint {
            ranges.binary_search_by(compare).is_ok()
        } else {
            ranges.iter().any(|r| compare(r) == Equal)
        }
    }
}

fn syntax(text: &str) -> impl Iterator<Item = ByteRange> + '_ {
    // Skip clean lines in one search. The first bang may be mid-line.
    let mut offset = text.find('!').unwrap_or(text.len());
    text[offset..]
        .split_inclusive('\n')
        .filter_map(move |line| {
            let start = offset;
            offset += line.len();
            (line.starts_with('!') && (start == 0 || text.as_bytes()[start - 1] == b'\n'))
                .then(|| ByteRange::new(start as u32, (start + 1) as u32).unwrap())
        })
}

fn syntax_error(range: ByteRange) -> Diagnostic {
    Diagnostic::new(
        Severity::Error,
        vec![Span::plain("A line can't start with `!`.")],
    )
    .with_category("parse")
    .with_range(range)
}

biome_plugin_sdk::generate_plugin_code!(SdkGuest, SdkGuest, Configuration; fix_all, debug_tree, debug_formatter_ir, config_issues);
