use serde::{Deserialize, Serialize};

use crate::{ByteRange, Span, TextEdit};

/// The result of `get_lint_diagnostics`, including syntax-only requests.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Analysis {
    /// The diagnostics found in the file. Defaults to none.
    #[serde(default)]
    pub diagnostics: Vec<Diagnostic>,
    /// Whether the text has parse errors. Defaults to `false`.
    #[serde(default)]
    pub has_errors: bool,
}

impl Analysis {
    /// Creates an analysis with no diagnostics.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the diagnostics of the analysis.
    #[must_use]
    pub fn with_diagnostics(mut self, diagnostics: Vec<Diagnostic>) -> Self {
        self.diagnostics = diagnostics;
        self
    }

    /// Sets whether the text has parse errors.
    #[must_use]
    pub fn with_has_errors(mut self, has_errors: bool) -> Self {
        self.has_errors = has_errors;
        self
    }
}

/// One problem that a plugin reports in a file.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Diagnostic {
    /// `lint/<group>/<rule>` or `assist/<group>/<action>` for an entry of
    /// `LintInfo.rules`, `parse` for a syntax error, or one of Biome's
    /// suppression categories for a problem with a suppression comment:
    /// `suppressions/parse`, `suppressions/unknownGroup`,
    /// `suppressions/unknownRule`, `suppressions/unknownAction`,
    /// `suppressions/unused` or `suppressions/incorrect`. Without a
    /// category, a diagnostic is a syntax diagnostic in the answer to a
    /// syntax request and a lint result otherwise; a lint result equal to a
    /// syntax error of the same file is reported once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// How serious the problem is.
    pub severity: Severity,
    /// The message, on a single line.
    pub message: Vec<Span>,
    /// The text that the diagnostic is about. Missing for a diagnostic about
    /// the whole file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<ByteRange>,
    /// Defaults to none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Tag>,
    /// Information printed below the message, in order. Defaults to none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub advices: Vec<Advice>,
    /// Code actions that fix or suppress the problem. Present only when the
    /// request asked for actions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    /// The URL of the documentation of the diagnostic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Plugin-defined data that the host does not interpret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<serde_json::Value>,
}

impl Diagnostic {
    /// Creates a diagnostic with a severity and a message, and no other data.
    #[must_use]
    pub fn new(severity: Severity, message: Vec<Span>) -> Self {
        Self {
            category: None,
            severity,
            message,
            range: None,
            tags: Vec::new(),
            advices: Vec::new(),
            actions: Vec::new(),
            link: None,
            extra: None,
        }
    }

    /// Sets the category: `lint/<group>/<rule>`, `assist/<group>/<action>`,
    /// `parse` or a suppression category such as `suppressions/unused`.
    #[must_use]
    pub fn with_category(mut self, category: impl Into<String>) -> Self {
        self.category = Some(category.into());
        self
    }

    /// Sets the range of the text that the diagnostic is about.
    #[must_use]
    pub const fn with_range(mut self, range: ByteRange) -> Self {
        self.range = Some(range);
        self
    }

    /// Sets the tags of the diagnostic.
    #[must_use]
    pub fn with_tags(mut self, tags: Vec<Tag>) -> Self {
        self.tags = tags;
        self
    }

    /// Sets the advices printed below the message.
    #[must_use]
    pub fn with_advices(mut self, advices: Vec<Advice>) -> Self {
        self.advices = advices;
        self
    }

    /// Sets the code actions that fix or suppress the diagnostic.
    #[must_use]
    pub fn with_actions(mut self, actions: Vec<Action>) -> Self {
        self.actions = actions;
        self
    }

    /// Sets the URL of the documentation of the diagnostic.
    #[must_use]
    pub fn with_link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    /// Sets plugin-defined data that the host does not interpret.
    #[must_use]
    pub fn with_extra(mut self, extra: serde_json::Value) -> Self {
        self.extra = Some(extra);
        self
    }
}

/// How serious a diagnostic is, from `hint` (least) to `fatal` (most).
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// A suggestion.
    Hint,
    /// Information that needs no action.
    Information,
    /// A problem that does not fail the run.
    Warning,
    /// A problem that fails the run.
    Error,
    /// A problem that stops processing of the file.
    Fatal,
}

/// A property of a diagnostic that changes how editors and reporters show it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Tag {
    /// The diagnostic has a fix.
    Fixable,
    /// The diagnostic reports a failure of the plugin, not of the file.
    Internal,
    /// The range is unused code. Editors may fade it.
    UnnecessaryCode,
    /// The range uses something deprecated. Editors may strike it through.
    DeprecatedCode,
    /// The diagnostic is shown only in verbose mode.
    Verbose,
}

/// Whether a code action can be applied without review.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Applicability {
    /// The action never changes the meaning of the code.
    Always,
    /// The action may change the meaning of the code.
    MaybeIncorrect,
}

/// Additional information printed below a diagnostic message.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Advice {
    /// A message.
    Log(LogAdvice),
    /// A list of messages.
    List(ListAdvice),
    /// A frame of the source text around a range.
    Frame(FrameAdvice),
    /// A command to suggest. The host shows it and never runs it.
    Command(CommandAdvice),
    /// The diff of a set of edits.
    Diff(DiffAdvice),
    /// A titled group of advices that are not groups.
    Group(GroupAdvice),
}

/// An `Advice` other than a group: the members of a `GroupAdvice`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LeafAdvice {
    /// A message.
    Log(LogAdvice),
    /// A list of messages.
    List(ListAdvice),
    /// A frame of the source text around a range.
    Frame(FrameAdvice),
    /// A command to suggest. The host shows it and never runs it.
    Command(CommandAdvice),
    /// The diff of a set of edits.
    Diff(DiffAdvice),
}

impl From<LeafAdvice> for Advice {
    fn from(advice: LeafAdvice) -> Self {
        match advice {
            LeafAdvice::Log(advice) => Self::Log(advice),
            LeafAdvice::List(advice) => Self::List(advice),
            LeafAdvice::Frame(advice) => Self::Frame(advice),
            LeafAdvice::Command(advice) => Self::Command(advice),
            LeafAdvice::Diff(advice) => Self::Diff(advice),
        }
    }
}

/// A message with a category that sets its prefix.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LogAdvice {
    /// The prefix of the message. Defaults to `none`.
    #[serde(default)]
    pub category: LogCategory,
    /// The message, on a single line.
    pub message: Vec<Span>,
}

impl LogAdvice {
    /// Creates a message advice.
    #[must_use]
    pub const fn new(category: LogCategory, message: Vec<Span>) -> Self {
        Self { category, message }
    }
}

/// The prefix of a `LogAdvice`. Defaults to `none`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum LogCategory {
    /// No prefix.
    #[default]
    None,
    /// An information prefix.
    Info,
    /// A warning prefix.
    Warn,
    /// An error prefix.
    Error,
}

/// A list of messages, one per item.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ListAdvice {
    /// The messages, one per item.
    pub items: Vec<Vec<Span>>,
}

impl ListAdvice {
    /// Creates a list advice.
    #[must_use]
    pub const fn new(items: Vec<Vec<Span>>) -> Self {
        Self { items }
    }
}

/// A frame of the source text of the file around `range`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FrameAdvice {
    /// The range to highlight in the frame.
    pub range: ByteRange,
}

impl FrameAdvice {
    /// Creates a frame advice.
    #[must_use]
    pub const fn new(range: ByteRange) -> Self {
        Self { range }
    }
}

/// A command line that the host shows as a suggestion. The host never runs
/// it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CommandAdvice {
    /// The command line.
    pub command: String,
}

impl CommandAdvice {
    /// Creates a command advice.
    #[must_use]
    pub fn new(command: impl Into<String>) -> Self {
        Self {
            command: command.into(),
        }
    }
}

/// The diff that a set of edits makes to the file.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DiffAdvice {
    /// The edits, sorted by range and not overlapping.
    pub edits: Vec<TextEdit>,
}

impl DiffAdvice {
    /// Creates a diff advice. The host rejects edits that are unsorted or
    /// overlap.
    #[must_use]
    pub const fn new(edits: Vec<TextEdit>) -> Self {
        Self { edits }
    }
}

/// A titled group of advices. A group cannot contain another group.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GroupAdvice {
    /// The title of the group, on a single line.
    pub title: Vec<Span>,
    /// The advices in the group, in order.
    pub advices: Vec<LeafAdvice>,
}

impl GroupAdvice {
    /// Creates a group advice.
    #[must_use]
    pub const fn new(title: Vec<Span>, advices: Vec<LeafAdvice>) -> Self {
        Self { title, advices }
    }
}

/// A code action: a set of edits that fixes or suppresses a diagnostic.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Action {
    /// The kind of the action.
    pub category: ActionCategory,
    /// The rule as `<group>/<rule>`, for actions that belong to a rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// Whether the action can be applied without review.
    pub applicability: Applicability,
    /// The message that describes the action, on a single line.
    pub message: Vec<Span>,
    /// The edits, sorted by range and not overlapping.
    pub edits: Vec<TextEdit>,
}

impl Action {
    /// Creates an action. The host rejects edits that are unsorted or overlap.
    #[must_use]
    pub const fn new(
        category: ActionCategory,
        applicability: Applicability,
        message: Vec<Span>,
        edits: Vec<TextEdit>,
    ) -> Self {
        Self {
            category,
            rule: None,
            applicability,
            message,
            edits,
        }
    }

    /// Sets the rule that the action belongs to, as `<group>/<rule>`.
    #[must_use]
    pub fn with_rule(mut self, rule: impl Into<String>) -> Self {
        self.rule = Some(rule.into());
        self
    }
}

/// The kind of a code action, as an editor code action kind such as
/// `quickFix` or `source.fixAll.myRule`.
///
/// The host accepts `quickFix`, `source`, `refactor` and `other`, including
/// dot-separated subtypes such as `source.fixAll` and `refactor.extract`.
/// Biome maps these to editor action kinds and adds its own `.biome` suffix.
#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ActionCategory {
    /// The editor code action kind, such as `quickFix`.
    pub kind: String,
}

impl ActionCategory {
    /// Creates a category of the given kind.
    #[must_use]
    pub fn new(kind: impl Into<String>) -> Self {
        Self { kind: kind.into() }
    }
}

#[cfg(test)]
#[path = "diagnostic.tests.rs"]
mod tests;
