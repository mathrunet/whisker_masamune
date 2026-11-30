//! Data handed to [`crate::MangaReader`].

use serde::{Deserialize, Serialize};

/// One page image.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PageSource {
    /// URL loaded by `whisker-image` (it may carry a short-lived token).
    pub url: String,
    /// Stable identity of the page (for example the URL without its token). The reader keys its
    /// per-page state (measured aspect ratio, reported overflows) by it, so refreshing the token
    /// does not reset them.
    pub cache_key: String,
}

impl PageSource {
    /// A page whose cache key is its URL without the query string.
    pub fn new(url: impl Into<String>) -> Self {
        let url = url.into();
        let cache_key = url.split('?').next().unwrap_or_default().to_string();
        Self { url, cache_key }
    }

    /// A page with an explicit cache key.
    pub fn with_cache_key(url: impl Into<String>, cache_key: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            cache_key: cache_key.into(),
        }
    }
}

/// Rectangle normalized to the page image (0.0 to 1.0 on both axes, origin at the top-left).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct NormalizedRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl NormalizedRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Outline of a balloon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BalloonShape {
    /// Speech balloon: fully rounded.
    #[default]
    Oval,
    /// Square box.
    Rect,
    /// Shout: spiky outline, drawn with a thicker border.
    Burst,
    /// Thought: rounded with a dashed border.
    Thought,
    /// Narration box: square corners.
    Narration,
}

/// Writing mode of a balloon's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Writing {
    /// Top to bottom, columns from right to left (Japanese tategaki).
    Vertical,
    /// Left to right, lines from top to bottom.
    Horizontal,
    /// Use the reader's `writing` prop.
    #[default]
    Auto,
}

impl Writing {
    /// `self`, or `default` for [`Writing::Auto`]. A default of `Auto` resolves to horizontal.
    pub fn resolve(self, default: Writing) -> Writing {
        match (self, default) {
            (Writing::Auto, Writing::Vertical) => Writing::Vertical,
            (Writing::Auto, _) => Writing::Horizontal,
            (value, _) => value,
        }
    }
}

/// Binding side, which decides where "next" is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingDirection {
    /// Right-bound (Japanese manga): the next page is on the left.
    #[default]
    Rtl,
    /// Left-bound (western comics): the next page is on the right.
    Ltr,
}

/// Placement and style of one blank balloon on a page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BalloonMeta {
    /// Key into the `dialogue` map.
    pub id: String,
    /// Page number, starting at 1.
    pub page: usize,
    /// Position on the page image.
    pub rect: NormalizedRect,
    #[serde(default)]
    pub shape: BalloonShape,
    /// Speaker, announced before the dialogue by screen readers.
    #[serde(default)]
    pub speaker: Option<String>,
    #[serde(default)]
    pub writing: Writing,
    /// Reading order within the page (ascending).
    #[serde(default)]
    pub order: i32,
    /// Font size before shrinking, in layout units (pt / dp).
    pub base_size: f32,
}

/// A balloon whose text did not fit even at the minimum size. The text is still drawn in full.
#[derive(Debug, Clone, PartialEq)]
pub struct BalloonOverflow {
    pub id: String,
    /// Page number, starting at 1.
    pub page: usize,
    /// The size the text was drawn at (`base_size * min_scale`).
    pub font_size: f32,
    /// Size of the area available to the text.
    pub box_width: f32,
    pub box_height: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balloon_meta_reads_snake_case_json() {
        let meta: BalloonMeta = serde_json::from_str(
            r#"{"id":"b1","page":2,"rect":{"x":0.1,"y":0.2,"width":0.3,"height":0.1},
                "shape":"thought","writing":"vertical","order":1,"base_size":13.0}"#,
        )
        .unwrap();
        assert_eq!(meta.shape, BalloonShape::Thought);
        assert_eq!(meta.writing, Writing::Vertical);
        assert_eq!(meta.speaker, None);
    }

    #[test]
    fn auto_writing_uses_the_default() {
        assert_eq!(Writing::Auto.resolve(Writing::Vertical), Writing::Vertical);
        assert_eq!(
            Writing::Auto.resolve(Writing::Horizontal),
            Writing::Horizontal
        );
        assert_eq!(
            Writing::Vertical.resolve(Writing::Horizontal),
            Writing::Vertical
        );
    }

    #[test]
    fn page_cache_key_drops_the_token() {
        let page = PageSource::new("https://edge.example/page/e1/001.webp?t=abc");
        assert_eq!(page.cache_key, "https://edge.example/page/e1/001.webp");
    }
}
