use serde::{Deserialize, Serialize};

use crate::ByteRange;

/// The parameters of the next `lint`, `fix_all` or `debug_*` call, sent with
/// `set_lint_request`.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LintRequest {
    /// The extension version of the request. A guest treats a missing
    /// version as the lowest version it exports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// The kinds of analysis to run. Empty means every kind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<AnalysisCategory>,
    /// Rules or groups to run, as `<group>` or `<group>/<rule>`. Empty means
    /// every enabled rule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only: Vec<String>,
    /// Rules or groups to skip, as `<group>` or `<group>/<rule>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skip: Vec<String>,
    /// Whether diagnostics include their code actions.
    #[serde(default)]
    pub actions: bool,
    /// The ranges to analyze. Empty means the whole file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<ByteRange>,
    /// The reason written into suppression comments that actions add.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suppression_reason: Option<String>,
    /// The fixes that `fix_all` applies. Missing means `safe`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix_mode: Option<FixMode>,
    /// The most diagnostics the host keeps for the file; it drops the rest.
    /// A guest may stop reporting diagnostics, and computing their actions,
    /// past this count. It caps only what is reported: `fix_all` still
    /// applies every fix its fix mode selects. Missing means no limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_diagnostics: Option<u32>,
}

impl LintRequest {
    /// Creates a request in extension version `version` with no categories,
    /// no rule filters, no actions and the whole file as its range.
    #[must_use]
    pub fn new(version: u32) -> Self {
        Self {
            version: Some(version),
            ..Self::default()
        }
    }

    /// Reads the `version` field of a JSON request without parsing the rest,
    /// so a guest that exports several extension versions can pick one before
    /// it reads fields whose meaning depends on it.
    ///
    /// Returns `None` when the JSON is malformed or has no valid `version`.
    pub fn peek_version(json: &[u8]) -> Option<u32> {
        #[derive(Deserialize)]
        struct VersionOnly {
            version: u32,
        }

        serde_json::from_slice::<VersionOnly>(json)
            .ok()
            .map(|request| request.version)
    }

    /// Sets the categories of analysis to run.
    #[must_use]
    pub fn with_categories(mut self, categories: Vec<AnalysisCategory>) -> Self {
        self.categories = categories;
        self
    }

    /// Sets the rules or groups to run, as `<group>` or `<group>/<rule>`.
    #[must_use]
    pub fn with_only(mut self, only: Vec<String>) -> Self {
        self.only = only;
        self
    }

    /// Sets the rules or groups to skip, as `<group>` or `<group>/<rule>`.
    #[must_use]
    pub fn with_skip(mut self, skip: Vec<String>) -> Self {
        self.skip = skip;
        self
    }

    /// Sets whether diagnostics include their code actions.
    #[must_use]
    pub const fn with_actions(mut self, actions: bool) -> Self {
        self.actions = actions;
        self
    }

    /// Sets the ranges to analyze. Empty means the whole file.
    #[must_use]
    pub fn with_ranges(mut self, ranges: Vec<ByteRange>) -> Self {
        self.ranges = ranges;
        self
    }

    /// Sets the reason written into suppression comments.
    #[must_use]
    pub fn with_suppression_reason(mut self, suppression_reason: impl Into<String>) -> Self {
        self.suppression_reason = Some(suppression_reason.into());
        self
    }

    /// Sets the fixes that `fix_all` applies.
    #[must_use]
    pub const fn with_fix_mode(mut self, fix_mode: FixMode) -> Self {
        self.fix_mode = Some(fix_mode);
        self
    }

    /// Sets the most diagnostics the host keeps for the file.
    #[must_use]
    pub const fn with_max_diagnostics(mut self, max_diagnostics: u32) -> Self {
        self.max_diagnostics = Some(max_diagnostics);
        self
    }
}

/// A kind of analysis that a `LintRequest` asks for.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum AnalysisCategory {
    /// Parse the file and report syntax errors only.
    Syntax,
    /// Run lint rules.
    Lint,
    /// Run assist actions.
    Assist,
}

/// The fixes that `fix_all` applies.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum FixMode {
    /// Safe fixes only.
    Safe,
    /// Safe and unsafe fixes.
    SafeAndUnsafe,
    /// Suppression comments for every diagnostic instead of fixes.
    Suppressions,
}

#[cfg(test)]
#[path = "request.tests.rs"]
mod tests;
