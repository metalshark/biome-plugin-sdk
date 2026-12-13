use serde::{Deserialize, Serialize};

/// A run of message text in one style. A message is a list of spans on a
/// single line.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Span {
    /// The text, on a single line.
    pub text: String,
    /// The style of the text. Defaults to `plain`, which is omitted on the wire.
    #[serde(default, skip_serializing_if = "SpanStyle::is_plain")]
    pub style: SpanStyle,
}

impl Span {
    /// Creates a span of plain text.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self::new(text, SpanStyle::Plain)
    }

    /// Creates a span of code, such as a name from the source.
    #[must_use]
    pub fn code(text: impl Into<String>) -> Self {
        Self::new(text, SpanStyle::Code)
    }

    /// Creates a span of emphasized text.
    #[must_use]
    pub fn emphasis(text: impl Into<String>) -> Self {
        Self::new(text, SpanStyle::Emphasis)
    }

    /// Creates a span of `text` in `style`.
    #[must_use]
    pub fn new(text: impl Into<String>, style: SpanStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }
}

/// The style of a `Span`. Defaults to `plain`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum SpanStyle {
    /// Ordinary text.
    #[default]
    Plain,
    /// Code, such as a name from the source.
    Code,
    /// Emphasized text.
    Emphasis,
}

impl SpanStyle {
    fn is_plain(&self) -> bool {
        *self == Self::Plain
    }
}
