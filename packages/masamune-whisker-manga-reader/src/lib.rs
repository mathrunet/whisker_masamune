//! Manga page reader for Whisker apps.
//!
//! [`MangaReader`] shows page images with the dialogue drawn into their blank balloons, so one
//! set of page art serves every language: vertical Japanese text (columns right to left with
//! vertical punctuation forms) or horizontal text, automatic shrinking to fit each balloon,
//! right- or left-bound page turning by edge taps and swipes, pinch zoom and pan of the page,
//! page prefetch, and screen reader
//! access to the dialogue in reading order.
//!
//! The layout rules are plain functions that can be used and tested on their own:
//! [`fit_font_size`], [`vertical_form`] / [`vertical_columns`], [`contain_rect`],
//! [`zone_action`], [`swipe_action`] and [`Zoom`].

mod fit;
mod model;
mod nav;
mod reader;
mod vertical;
mod zoom;

pub use fit::{
    FitResult, LATIN_ADVANCE, LINE_HEIGHT, SPACE_ADVANCE, TextBox, fit_font_size, is_full_width,
    wrapped_line_count,
};
pub use model::{
    BalloonMeta, BalloonOverflow, BalloonShape, NormalizedRect, PageSource, ReadingDirection,
    Writing,
};
pub use nav::{
    NavAction, Rect, SWIPE_DISTANCE, Step, Zone, contain_rect, next_zone, place, prefetch_range,
    step, swipe_action, zone_action, zone_at,
};
pub use reader::{
    DEFAULT_PAGE_ASPECT, DEFAULT_TRANSITION_MS, MangaReader, MangaReaderColors, MangaReaderProps,
};
pub use vertical::{to_vertical, vertical_columns, vertical_form};
pub use zoom::{DEFAULT_MAX_ZOOM, MIN_ZOOM, PAN_SLOP, ZOOM_SNAP, Zoom, span};
