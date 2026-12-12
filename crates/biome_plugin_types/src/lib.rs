//! Serializable types of the Biome lint extension for WebAssembly language
//! plugins.
//!
//! A language plugin is a WebAssembly module that implements dprint's plugin
//! protocol, schema version 4, for formatting. A plugin that also exports
//! `biome_plugin_version_1` speaks the lint extension: additional exports
//! that exchange the JSON documents defined here through dprint's shared
//! buffer. The host and the guest SDK both depend on this crate, so the two
//! sides of the protocol share one definition.
//!
//! | Export | Input | Output |
//! |---|---|---|
//! | `get_lint_info` | [`LintInfoRequest`] | [`LintInfo`] |
//! | `set_lint_request` | [`LintRequest`] | |
//! | `get_lint_diagnostics` | | [`Analysis`] |
//! | `get_config_issues` | | a list of [`ConfigIssue`] |
//!
//! JSON uses camelCase names. Offsets are UTF-8 byte offsets into the text of
//! the same call. A reader ignores fields it does not know, so a field with a
//! default can be added without a new extension version.
//!
//! The crate has no dependency on other Biome crates. Conversions to Biome
//! types live in the host and in the guest SDK.

#![deny(clippy::use_self)]
#![warn(missing_docs)]

mod config;
mod diagnostic;
mod info;
mod markup;
mod range;
mod request;

pub use config::ConfigIssue;
pub use diagnostic::{
    Action, ActionCategory, Advice, Analysis, Applicability, CommandAdvice, Diagnostic, DiffAdvice,
    FrameAdvice, GroupAdvice, LeafAdvice, ListAdvice, LogAdvice, LogCategory, Severity, Tag,
};
pub use info::{FixKind, GlobalKey, LanguageInfo, LintInfo, LintInfoRequest, RuleInfo, RuleKind};
pub use markup::{Span, SpanStyle};
pub use range::{ByteRange, TextEdit};
pub use request::{AnalysisCategory, FixMode, LintRequest};
