//! A language plugin for `.sdk` files, built with `biome_plugin_sdk`.
//!
//! Formatting appends a final newline. The rule `style/noThing` reports every
//! `thing`, `fix_all` replaces each with `item`, and a line starting with `!`
//! is a syntax error. Every option is unknown, so each is a configuration
//! issue.

use biome_plugin_sdk::types::{
    Analysis, AnalysisCategory, ByteRange, ConfigIssue, Diagnostic, LintInfo, LintInfoRequest,
    LintRequest, RuleInfo, Severity, Span,
};
use biome_plugin_sdk::{AnalysisInput, FixOutcome, LintHandler};
use dprint_core::configuration::{ConfigKeyMap, GlobalConfiguration};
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
        _config: ConfigKeyMap,
        _global_config: &GlobalConfiguration,
    ) -> PluginResolveConfigurationResult<Configuration> {
        PluginResolveConfigurationResult {
            file_matching: FileMatchingInfo {
                file_extensions: vec!["sdk".to_string()],
                file_names: Vec::new(),
                additive: false,
            },
            diagnostics: Vec::new(),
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
        let text = String::from_utf8(request.file_bytes)?;
        if text.lines().any(|line| line.starts_with('!')) {
            return Err(FormatError::new("a line starts with `!`"));
        }
        Ok((!text.ends_with('\n')).then(|| format!("{text}\n").into_bytes()))
    }
}

impl LintHandler<Configuration> for SdkGuest {
    fn lint_info(&mut self, _request: &LintInfoRequest) -> LintInfo {
        LintInfo::new("sdk", "SDK guest").with_rules(vec![RuleInfo::new(
            "style",
            "noThing",
            Severity::Warning,
            "0.0.0",
            "Disallows `thing`.",
        )])
    }

    fn lint(
        &mut self,
        request: &LintRequest,
        input: AnalysisInput<'_, Configuration>,
    ) -> Result<Analysis, String> {
        let wants =
            |category| request.categories.is_empty() || request.categories.contains(&category);
        let mut diagnostics = Vec::new();
        if wants(AnalysisCategory::Syntax) {
            diagnostics.extend(syntax(input.text));
        }
        if wants(AnalysisCategory::Lint) {
            diagnostics.extend(input.text.match_indices("thing").map(|(start, _)| {
                Diagnostic::new(Severity::Warning, vec![Span::plain("Use `item`.")])
                    .with_category("lint/style/noThing")
                    .with_range(ByteRange::new(start as u32, (start + 5) as u32).unwrap())
            }));
        }
        let has_errors = diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error);
        Ok(Analysis::new()
            .with_diagnostics(diagnostics)
            .with_has_errors(has_errors))
    }

    fn syntax_diagnostics(
        &mut self,
        input: AnalysisInput<'_, Configuration>,
    ) -> Result<Analysis, String> {
        let diagnostics: Vec<_> = syntax(input.text).collect();
        let has_errors = !diagnostics.is_empty();
        Ok(Analysis::new()
            .with_diagnostics(diagnostics)
            .with_has_errors(has_errors))
    }

    fn fix_all(
        &mut self,
        request: &LintRequest,
        input: AnalysisInput<'_, Configuration>,
    ) -> Result<FixOutcome, String> {
        if !input.text.contains("thing") {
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
        Ok(format!("[{:?}, hard_line_break]", input.text.trim_end()))
    }

    fn config_issues(
        &mut self,
        raw: &ConfigKeyMap,
        _global: &GlobalConfiguration,
        _config: &Configuration,
    ) -> Vec<ConfigIssue> {
        raw.keys()
            .map(|key| ConfigIssue::new(vec![key.clone()], Severity::Warning, "Unknown option."))
            .collect()
    }
}

fn syntax(text: &str) -> impl Iterator<Item = Diagnostic> + '_ {
    let mut offset = 0;
    text.split_inclusive('\n').filter_map(move |line| {
        let start = offset;
        offset += line.len();
        line.starts_with('!').then(|| {
            Diagnostic::new(
                Severity::Error,
                vec![Span::plain("A line can't start with `!`.")],
            )
            .with_category("parse")
            .with_range(ByteRange::new(start as u32, (start + 1) as u32).unwrap())
        })
    })
}

biome_plugin_sdk::generate_plugin_code!(SdkGuest, SdkGuest, Configuration; fix_all, debug_tree, debug_formatter_ir, config_issues);
