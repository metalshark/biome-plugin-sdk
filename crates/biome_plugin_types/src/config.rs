use serde::{Deserialize, Serialize};

use crate::Severity;

/// A problem with the plugin options, returned by `get_config_issues`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ConfigIssue {
    /// The key segments from the root of the plugin options to the value,
    /// such as `["linter", "rules", "style"]`. Empty for the root.
    #[serde(default)]
    pub path: Vec<String>,
    /// How serious the issue is.
    pub severity: Severity,
    /// The message, on a single line.
    pub message: String,
    /// A suggestion for fixing the issue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// The keys accepted at `path`, for an unknown key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known_keys: Vec<String>,
}

impl ConfigIssue {
    /// Creates an issue at `path` with no hint and no known keys.
    #[must_use]
    pub fn new(path: Vec<String>, severity: Severity, message: impl Into<String>) -> Self {
        Self {
            path,
            severity,
            message: message.into(),
            hint: None,
            known_keys: Vec::new(),
        }
    }

    /// Sets a suggestion for fixing the issue.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Sets the keys accepted at the path of the issue.
    #[must_use]
    pub fn with_known_keys(mut self, known_keys: Vec<String>) -> Self {
        self.known_keys = known_keys;
        self
    }
}

#[cfg(test)]
#[path = "config.tests.rs"]
mod tests;
