use serde::{Deserialize, Deserializer, Serialize};

/// A range of UTF-8 byte offsets into the text of one call, from `start`
/// (inclusive) to `end` (exclusive). `start` is never after `end`.
/// Ordering compares the start first, then the end.
///
/// The host rejects the entire analysis if an endpoint falls outside the
/// text or splits a UTF-8 character. Each edit list must be sorted by start
/// offset and contain no overlapping edits.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ByteRange {
    /// The offset of the first byte in the range.
    #[cfg_attr(feature = "schema", schemars(range(max = 4_294_967_295_u32)))]
    start: u32,
    /// The offset just past the last byte in the range.
    #[cfg_attr(feature = "schema", schemars(range(max = 4_294_967_295_u32)))]
    end: u32,
}

impl ByteRange {
    /// Creates a range from `start` to `end`. Returns `None` when `start` is
    /// after `end`.
    #[must_use]
    pub const fn new(start: u32, end: u32) -> Option<Self> {
        if start > end {
            None
        } else {
            Some(Self { start, end })
        }
    }

    /// Returns the offset of the first byte in the range.
    pub const fn start(&self) -> u32 {
        self.start
    }

    /// Returns the offset just past the last byte in the range.
    pub const fn end(&self) -> u32 {
        self.end
    }
}

impl<'de> Deserialize<'de> for ByteRange {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Unchecked {
            start: u32,
            end: u32,
        }

        let Unchecked { start, end } = Unchecked::deserialize(deserializer)?;
        Self::new(start, end).ok_or_else(|| {
            serde::de::Error::custom(format!("range start {start} is after its end {end}"))
        })
    }
}

/// Replaces the bytes in `range` with `replacement`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TextEdit {
    /// The bytes to replace. An empty range inserts `replacement`.
    pub range: ByteRange,
    /// The new text. An empty string deletes the range.
    pub replacement: String,
}

impl TextEdit {
    /// Creates an edit that replaces `range` with `replacement`.
    #[must_use]
    pub fn new(range: ByteRange, replacement: impl Into<String>) -> Self {
        Self {
            range,
            replacement: replacement.into(),
        }
    }
}

#[cfg(test)]
#[path = "range.tests.rs"]
mod tests;
