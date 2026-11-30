//! Font size fitting for balloon text.
//!
//! The estimate uses fixed glyph advances instead of measuring with the platform font, so it is
//! deterministic and testable: full-width (CJK) characters advance 1.0 em, other characters about
//! [`LATIN_ADVANCE`] em, and lines (or vertical columns) are [`LINE_HEIGHT`] em apart.

use crate::model::{BalloonShape, Writing};
use crate::vertical::vertical_columns;

/// Average advance of a proportional (Latin) character, in em.
pub const LATIN_ADVANCE: f32 = 0.55;
/// Advance of a space, in em.
pub const SPACE_ADVANCE: f32 = 0.3;
/// Distance between lines (horizontal) or columns (vertical), in em.
pub const LINE_HEIGHT: f32 = 1.2;

/// Size of the area text is laid out in, in layout units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextBox {
    pub width: f32,
    pub height: f32,
}

impl TextBox {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// The text area inside a balloon of `width` x `height` with the given outline: the
    /// rectangle inscribed in an oval (about 71 % of each side), a little less for bursts, and
    /// a small fixed inset for square boxes.
    pub fn inside(shape: BalloonShape, width: f32, height: f32) -> Self {
        let (ratio, inset) = match shape {
            BalloonShape::Oval | BalloonShape::Thought => (0.72, 0.0),
            BalloonShape::Burst => (0.62, 0.0),
            BalloonShape::Rect | BalloonShape::Narration => (1.0, 4.0),
        };
        Self {
            width: (width * ratio - inset * 2.0).max(0.0),
            height: (height * ratio - inset * 2.0).max(0.0),
        }
    }
}

/// Outcome of [`fit_font_size`].
#[derive(Debug, Clone, PartialEq)]
pub struct FitResult {
    /// Font size to draw at.
    pub font_size: f32,
    /// Whether the text fits the box at `font_size`. `false` means the minimum size was reached
    /// and the text still overflows; it is drawn in full anyway.
    pub fits: bool,
    /// Vertical writing: the columns in reading order (rightmost first). Horizontal writing:
    /// empty (the platform wraps the text).
    pub columns: Vec<String>,
}

/// Whether `c` takes a full em (CJK ideographs, kana, full-width forms and CJK punctuation).
pub fn is_full_width(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE10..=0xFE19
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x20000..=0x3FFFD)
        || c == '…'
}

fn advance(c: char) -> f32 {
    if c.is_whitespace() {
        SPACE_ADVANCE
    } else if is_full_width(c) {
        1.0
    } else {
        LATIN_ADVANCE
    }
}

/// Number of lines `text` needs when wrapped to `max_width` em. Latin words wrap at spaces (a
/// word longer than the line is broken by character); full-width characters may break anywhere.
/// `\n` forces a break.
pub fn wrapped_line_count(text: &str, max_width: f32) -> usize {
    let mut lines = 0;
    for paragraph in text.split('\n') {
        lines += paragraph_lines(paragraph, max_width);
    }
    lines.max(1)
}

fn paragraph_lines(paragraph: &str, max_width: f32) -> usize {
    // Units that may not be split: a Latin word, or a single full-width character.
    let mut units: Vec<(f32, bool)> = Vec::new(); // (width, is_space)
    let mut word = 0.0_f32;
    for c in paragraph.chars() {
        if c.is_whitespace() || is_full_width(c) {
            if word > 0.0 {
                units.push((word, false));
                word = 0.0;
            }
            units.push((advance(c), c.is_whitespace()));
        } else {
            word += advance(c);
        }
    }
    if word > 0.0 {
        units.push((word, false));
    }

    let mut lines = 1;
    let mut x = 0.0_f32;
    for (width, is_space) in units {
        if is_space {
            // Spaces at the end of a line collapse.
            if x > 0.0 {
                x += width;
            }
            continue;
        }
        if x + width <= max_width + f32::EPSILON {
            x += width;
        } else if width <= max_width {
            lines += 1;
            x = width;
        } else {
            // Break an over-long word by character.
            let mut rest = width;
            if x > 0.0 {
                lines += 1;
            }
            while rest > max_width {
                rest -= max_width.max(LATIN_ADVANCE);
                lines += 1;
            }
            x = rest;
        }
    }
    lines
}

/// Whether `text` fits `area` at `font_size`; for vertical writing also returns the columns.
fn layout(text: &str, area: TextBox, writing: Writing, font_size: f32) -> (bool, Vec<String>) {
    if font_size <= 0.0 {
        return (false, Vec::new());
    }
    match writing {
        Writing::Vertical => {
            let per_column = (area.height / font_size).floor().max(1.0) as usize;
            let columns = vertical_columns(text, per_column);
            let count = columns.len() as f32;
            let width = font_size * (1.0 + LINE_HEIGHT * (count - 1.0));
            let height_ok = font_size <= area.height + f32::EPSILON;
            (height_ok && width <= area.width + f32::EPSILON, columns)
        }
        _ => {
            let max_width = area.width / font_size;
            let lines = wrapped_line_count(text, max_width) as f32;
            let height = font_size * LINE_HEIGHT * lines;
            let width_ok = max_width >= LATIN_ADVANCE;
            (width_ok && height <= area.height + f32::EPSILON, Vec::new())
        }
    }
}

/// Picks the font size for `text` in `area`.
///
/// Starts at `base` and decreases by `step` until the text fits, but never below
/// `base * min_scale`. If it still does not fit at the minimum, the minimum is returned with
/// `fits: false`; the caller draws the whole text anyway (no truncation) and reports it.
/// [`Writing::Auto`] is treated as horizontal; resolve it first with [`Writing::resolve`].
pub fn fit_font_size(
    text: &str,
    area: TextBox,
    writing: Writing,
    base: f32,
    min_scale: f32,
    step: f32,
) -> FitResult {
    let min = base * min_scale.clamp(0.0, 1.0);
    let step = if step > 0.0 { step } else { base.max(1.0) };
    let mut size = base;
    loop {
        let (fits, columns) = layout(text, area, writing, size);
        if fits {
            return FitResult {
                font_size: size,
                fits: true,
                columns,
            };
        }
        let next = size - step;
        if next < min - 1e-4 {
            if size > min + 1e-4 {
                // The last step overshoots the minimum: try the minimum itself.
                size = min;
                continue;
            }
            return FitResult {
                font_size: size,
                fits: false,
                columns,
            };
        }
        size = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_that_fits_keeps_the_base_size() {
        let result = fit_font_size(
            "はい",
            TextBox::new(20.0, 100.0),
            Writing::Vertical,
            13.0,
            0.7,
            0.5,
        );
        assert_eq!(result.font_size, 13.0);
        assert!(result.fits);
        assert_eq!(result.columns, vec!["はい"]);
    }

    #[test]
    fn vertical_text_shrinks_in_half_point_steps() {
        // 8 characters in a 52 high box: 13pt -> 4 per column, 2 columns need 13 * 2.2 = 28.6.
        // A 27 wide box rejects 13 and 12.5 (12.5 * 2.2 = 27.5) and accepts 12 (26.4).
        let result = fit_font_size(
            "あいうえおかきく",
            TextBox::new(27.0, 52.0),
            Writing::Vertical,
            13.0,
            0.7,
            0.5,
        );
        assert_eq!(result.font_size, 12.0);
        assert!(result.fits);
        assert_eq!(result.columns, vec!["あいうえ", "おかきく"]);
    }

    #[test]
    fn overflow_stops_at_the_minimum_scale() {
        let text = "あ".repeat(200);
        let result = fit_font_size(
            &text,
            TextBox::new(30.0, 30.0),
            Writing::Vertical,
            13.0,
            0.7,
            0.5,
        );
        assert!(!result.fits);
        assert!((result.font_size - 9.1).abs() < 1e-4);
        // Nothing is dropped.
        assert_eq!(result.columns.concat().chars().count(), 200);
    }

    #[test]
    fn horizontal_text_wraps_words() {
        // "Hello there" = 5 * 0.55 + 0.3 + 5 * 0.55 = 5.8 em on one line.
        assert_eq!(wrapped_line_count("Hello there", 6.0), 1);
        assert_eq!(wrapped_line_count("Hello there", 4.0), 2);
        assert_eq!(wrapped_line_count("a\nb", 10.0), 2);
        // Full-width characters break anywhere.
        assert_eq!(wrapped_line_count("あいうえお", 2.0), 3);
    }

    #[test]
    fn horizontal_text_shrinks_until_it_fits() {
        // "We have to go now!" is 8.9 em wide. In a 100 x 25 box, 12pt (8.3 em per line) and
        // 11.5pt (8.7 em) need two lines (28.8 / 27.6 high); 11pt (9.1 em) fits on one.
        let result = fit_font_size(
            "We have to go now!",
            TextBox::new(100.0, 25.0),
            Writing::Horizontal,
            12.0,
            0.7,
            0.5,
        );
        assert!(result.fits);
        assert_eq!(result.font_size, 11.0);
        assert!(result.columns.is_empty());
    }

    #[test]
    fn inner_box_depends_on_the_shape() {
        let oval = TextBox::inside(BalloonShape::Oval, 100.0, 50.0);
        assert!((oval.width - 72.0).abs() < 1e-4);
        let rect = TextBox::inside(BalloonShape::Narration, 100.0, 50.0);
        assert_eq!(rect, TextBox::new(92.0, 42.0));
    }
}
