# masamune-whisker-manga-reader

Manga page reader for Whisker apps. The page art has blank balloons; the reader draws the
dialogue of the reader's language into them, so one set of pages serves every language.

- **Balloons**: positioned by a rectangle normalized to the page image, following the fitted
  ("contain") image on any screen. Oval, rect, burst, thought and narration outlines (turn
  them off with `draw_balloon_shapes: false` when the art already has clean balloons).
- **Vertical Japanese**: characters top to bottom in columns laid out right to left,
  punctuation and brackets replaced by vertical presentation forms (`、。ー（）「」…` ->
  `︑︒丨︵︶﹁﹂︙`), closing punctuation hanging at the end of a column.
- **Auto-shrink**: from each balloon's `base_size` down by `step` (0.5) to
  `base_size * min_scale` (70 %). Text that still does not fit is drawn in full at the minimum
  and reported through `on_overflow`; nothing is truncated.
- **Page turning**: taps on the outer 15 % of each side and horizontal swipes. Right-bound books
  (`ReadingDirection::Rtl`) advance with the left edge and a swipe to the right, left-bound books
  (`Ltr`) with the right edge and a swipe to the left. A short slide (240 ms) shows the new page.
  Tapping the middle calls `on_tap_center`; moving on from the last page calls `on_complete`.
- **Pinch zoom**: two fingers enlarge the page up to `max_zoom` (3x; 1 turns it off) around
  their midpoint. On an enlarged page one finger pans (the page always covers the reader) instead
  of swiping, a pinch or pan never counts as a tap, a pinch released below 1.05x returns to the
  fitted page, and every page change starts fitted.
- **Prefetch**: the next `prefetch` (2) pages are warmed with `whisker_image::prefetch`.
- **Accessibility**: the page is an image labelled by `a11y_page_label` ("Page 3 of 8");
  balloons are text elements labelled with their dialogue (speaker as hint) in reading order.
  `page_identifier`, `next_zone_identifier`, `prev_zone_identifier` and
  `balloon_identifier_prefix` (balloon `n` in reading order is `{prefix}{n}`, starting at 1) let
  UI automation such as Maestro find them.

No colors are hard-coded: pass the theme's colors in `colors: MangaReaderColors { .. }`.

## Usage

```rust,ignore
use masamune_whisker_manga_reader::*;

let pages = vec![PageSource::new("https://example.com/page/e1/001.webp?t=token")];
let balloons = vec![BalloonMeta {
    id: "b1".into(),
    page: 1,
    rect: NormalizedRect::new(0.62, 0.08, 0.18, 0.22),
    shape: BalloonShape::Oval,
    speaker: Some("Komaru".into()),
    writing: Writing::Auto,
    order: 1,
    base_size: 13.0,
}];
let dialogue = HashMap::from([("b1".to_string(), "えー、はい。".to_string())]);

render! {
    MangaReader(
        pages: pages,
        balloons: balloons,
        dialogue: dialogue,
        direction: ReadingDirection::Rtl,
        writing: Writing::Vertical,
        font_family: "GenEiAntiqueN".to_string(),
        colors: MangaReaderColors { background: palette().ink_canvas, ..Default::default() },
        initial_page: 0,
        a11y_page_label: Callback::new(|(n, total)| l().page_label(n, total)),
        page_identifier: "s03_page".to_string(),
        next_zone_identifier: "s03_next_zone".to_string(),
        next_zone_label: l().next_page(),
        balloon_identifier_prefix: "s03_balloon_".to_string(),
        on_page_change: Callback::new(move |index| controller.on_page_change(index)),
        on_complete: Callback::new(move |()| controller.complete()),
        on_tap_center: Callback::new(move |()| chrome.toggle()),
        on_overflow: Callback::new(|overflow: BalloonOverflow| log::warn!("overflow {}", overflow.id)),
    )
}
```

`pages`, `balloons` and `dialogue` are signals: a refreshed page URL (new token) keeps the
position as long as `cache_key` stays the same (`PageSource::new` uses the URL without its query).
Pass `current: RwSignal<usize>` to read or set the page from outside. Page indexes (`initial_page`,
`current`, `on_page_change`) start at 0; page numbers (`BalloonMeta::page`, `a11y_page_label`)
start at 1.

Until a page image reports its size, its aspect ratio is `page_aspect` (2/3).

## Layout functions

The rules are plain functions with unit tests and can be used by tools that check manuscripts:

| Function | Purpose |
|---|---|
| `fit_font_size(text, TextBox, writing, base, min_scale, step) -> FitResult` | Font size (and vertical columns) for a balloon |
| `TextBox::inside(shape, width, height)` | Text area inside a balloon outline |
| `vertical_form(c)`, `to_vertical(text)`, `vertical_columns(text, per_column)` | Vertical forms and column breaking |
| `contain_rect(width, height, aspect)`, `place(rect, image)` | Displayed image and balloon rectangles |
| `zone_at`, `zone_action`, `swipe_action`, `step` | Tap zones, swipes and page stepping by binding |
| `Zoom::pinch`, `Zoom::pan`, `Zoom::settled`, `span` | Pinch zoom and pan of the page |

The fit uses fixed advances (full-width 1.0 em, Latin 0.55 em, line or column pitch 1.2 em),
so it is deterministic but approximate for proportional fonts.
