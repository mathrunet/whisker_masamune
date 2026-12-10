//! The `MangaReader` component.

use std::collections::HashMap;
use std::rc::Rc;

use whisker::css::data_type_ext::PositionKeyword;
use whisker::css::{
    LineHeight, Overflow, PointerEvents, Position, PositionKind, TextAlign, Transform, TransformFn,
};
use whisker::event::TouchEvent;
use whisker::prelude::*;
use whisker::{AnimConfig, AnimationController};
use whisker_image::{Image, ImageEvent, ImageMode};

use crate::fit::{FitResult, LINE_HEIGHT, TextBox, fit_font_size};
use crate::model::{
    BalloonMeta, BalloonOverflow, BalloonShape, PageSource, ReadingDirection, Writing,
};
use crate::nav::{
    NavAction, Rect, Step, Zone, contain_rect, place, prefetch_range, step as nav_step,
    swipe_action, zone_action,
};
use crate::vertical::to_vertical;
use crate::zoom::{DEFAULT_MAX_ZOOM, PAN_SLOP, Zoom, span};

/// Default page aspect ratio (width / height) used until the image reports its size.
pub const DEFAULT_PAGE_ASPECT: f32 = 2.0 / 3.0;
/// Default page transition, in milliseconds.
pub const DEFAULT_TRANSITION_MS: u32 = 240;
/// Share of the container width the slide moves the incoming page by.
const SLIDE_DISTANCE: f32 = 0.25;
/// Fade-in of the balloons once their page image is drawn, matching the image cross-fade.
const BALLOON_FADE_MS: u32 = 200;

/// Whether the balloons of the page at `src` may be drawn: only once that image has loaded,
/// so the dialogue never shows over an empty page.
fn balloons_ready(src: &str, loaded: Option<&str>) -> bool {
    !src.is_empty() && loaded == Some(src)
}

/// A balloon of the shown page, laid out for drawing.
#[derive(Clone, PartialEq)]
struct BalloonItem {
    /// Changes whenever anything drawn changes, so the balloon is rebuilt.
    key: String,
    id: String,
    page: usize,
    /// Position in the reading order, starting at 1.
    number: usize,
    text: String,
    speaker: Option<String>,
    writing: Writing,
    shape: BalloonShape,
    rect: Rect,
    area: TextBox,
    fit: FitResult,
}

fn absolute(rect: Rect) -> Css {
    css!(
        position: PositionKind::Absolute,
        left: px(rect.x),
        top: px(rect.y),
        width: px(rect.width),
        height: px(rect.height),
    )
}

fn fill() -> Css {
    css!(
        position: PositionKind::Absolute,
        left: px(0),
        top: px(0),
        right: px(0),
        bottom: px(0),
    )
}

/// Colors of the reader. Every default is neutral; pass the app's theme colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MangaReaderColors {
    /// Canvas around the page.
    pub background: Color,
    /// Balloon fill.
    pub balloon: Color,
    /// Balloon outline.
    pub balloon_border: Color,
    /// Dialogue text.
    pub text: Color,
}

impl Default for MangaReaderColors {
    fn default() -> Self {
        Self {
            background: Color::rgb(17, 17, 17),
            balloon: Color::rgb(255, 255, 255),
            balloon_border: Color::rgb(0, 0, 0),
            text: Color::rgb(0, 0, 0),
        }
    }
}

fn balloon_style(item: &BalloonItem, colors: MangaReaderColors, draw_shapes: bool) -> Css {
    let mut style = absolute(item.rect)
        .merge(css!(
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            pointer_events: PointerEvents::None,
        ))
        .overflow(Overflow::Visible);
    if draw_shapes {
        let border = match item.shape {
            BalloonShape::Thought => Border::new().width(px(1.5)).dashed(),
            BalloonShape::Burst => Border::new().width(px(3.0)).solid(),
            _ => Border::new().width(px(1.5)).solid(),
        };
        style = style
            .background_color(colors.balloon)
            .border(border.color(colors.balloon_border));
        style = match item.shape {
            BalloonShape::Oval | BalloonShape::Thought => style.border_radius(percent(50)),
            BalloonShape::Burst => {
                style.border_radius(px(item.rect.height.min(item.rect.width) * 0.2))
            }
            BalloonShape::Rect | BalloonShape::Narration => style,
        };
    }
    style
}

fn balloon_accessibility(item: &BalloonItem, prefix: Option<&str>) -> Accessibility {
    let mut a11y = Accessibility::new()
        .label(item.text.clone())
        .role(AccessibilityRole::Text);
    if let Some(speaker) = &item.speaker {
        a11y = a11y.hint(speaker.clone());
    }
    if let Some(prefix) = prefix {
        a11y = a11y.identifier(format!("{prefix}{}", item.number));
    }
    a11y
}

fn balloon_text(item: &BalloonItem, font_family: &str, color: Color) -> Element {
    let size = item.fit.font_size;
    let mut base = css!(font_size: px(size), color: color);
    if !font_family.is_empty() {
        base = base.font_family(font_family.to_string());
    }
    match item.writing {
        Writing::Vertical => {
            let columns: Vec<(usize, String)> = item
                .fit
                .columns
                .iter()
                .map(|column| {
                    to_vertical(column)
                        .chars()
                        .map(String::from)
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .enumerate()
                .collect();
            let column_style = base
                .clone()
                .width(px(size))
                .line_height(LineHeight::Number(1.0))
                .text_align(TextAlign::Center);
            render! {
                View(
                    style: css!(
                        flex_direction: FlexDirection::RowReverse,
                        align_items: AlignItems::FlexStart,
                        justify_content: JustifyContent::Center,
                        gap: px(size * (LINE_HEIGHT - 1.0)),
                    ),
                    accessibility: Accessibility::new().hidden(true),
                ) {
                    ForEach(
                        each: move || columns.clone(),
                        key: |(index, _): &(usize, String)| *index,
                        children: move |column: ReadSignal<(usize, String)>| {
                            let (_, value) = column.get_untracked();
                            render! {
                                Text(value: value, style: column_style.clone())
                            }
                        },
                    )
                }
            }
        }
        _ => {
            let style = base
                .width(px(item.area.width))
                .line_height(LineHeight::Number(LINE_HEIGHT))
                .text_align(TextAlign::Center);
            let value = item.text.clone();
            render! {
                View(accessibility: Accessibility::new().hidden(true)) {
                    Text(value: value, style: style)
                }
            }
        }
    }
}

/// Manga page reader with dialogue drawn into the blank balloons of each page.
///
/// Shows one page at a time, fitted ("contain") and centered on the `colors.background` canvas.
/// The balloons of the page (`balloons` whose `page` is the shown page number) are positioned by
/// their normalized `rect` over the displayed image, filled with their text from `dialogue`
/// (balloon id -> text) and drawn vertically (columns right to left, punctuation in vertical
/// forms) or horizontally. Text that does not fit is shrunk by `step` down to
/// `base_size * min_scale`; if it still does not fit it is drawn in full at the minimum and
/// `on_overflow` is called.
///
/// Tapping the outer `edge_zone` of the width turns the page: the left edge goes to the next
/// page for [`ReadingDirection::Rtl`], the right edge for [`ReadingDirection::Ltr`]. Swipes pull
/// the next page in from its side (to the right for `Rtl`). Tapping the middle calls
/// `on_tap_center`. Going forward from the last page calls `on_complete` and stays on it. The
/// next `prefetch` pages are prefetched with `whisker_image::prefetch`.
///
/// Page indexes in `initial_page`, `current` and `on_page_change` start at 0; page numbers in
/// [`BalloonMeta::page`], [`BalloonOverflow::page`] and `a11y_page_label` start at 1.
///
/// For UI automation, `page_identifier` names the page (its label is `a11y_page_label`),
/// `next_zone_identifier` / `prev_zone_identifier` the tap zones, and balloon `n` (1-based in
/// reading order) is `{balloon_identifier_prefix}{n}` labelled with its dialogue.
///
/// ```ignore
/// render! {
///     MangaReader(
///         pages: pages,
///         balloons: balloons,
///         dialogue: dialogue,
///         direction: ReadingDirection::Rtl,
///         writing: Writing::Vertical,
///         font_family: "GenEiAntiqueN".to_string(),
///         colors: MangaReaderColors { background: palette().ink_canvas, ..Default::default() },
///         a11y_page_label: Callback::new(|(n, total)| format!("Page {n} of {total}")),
///         page_identifier: "s03_page".to_string(),
///         next_zone_identifier: "s03_next_zone".to_string(),
///         balloon_identifier_prefix: "s03_balloon_".to_string(),
///         on_page_change: Callback::new(move |index| controller.on_page_change(index)),
///         on_complete: Callback::new(move |()| controller.complete()),
///     )
/// }
/// ```
#[component]
pub fn manga_reader(
    /// Pages in reading order.
    pages: Signal<Vec<PageSource>>,
    /// Balloons of every page.
    #[prop(default = Vec::new().into())]
    balloons: Signal<Vec<BalloonMeta>>,
    /// Balloon id -> dialogue. Missing entries draw an empty balloon.
    #[prop(default = HashMap::new().into())]
    dialogue: Signal<HashMap<String, String>>,
    #[prop(default = ReadingDirection::Rtl)] direction: ReadingDirection,
    /// Writing mode of balloons whose own mode is [`Writing::Auto`].
    #[prop(default = Writing::Vertical)]
    writing: Writing,
    /// Font family of the dialogue (registered with masamune-whisker-fonts). Empty uses the
    /// platform font.
    #[prop(default = String::new())]
    font_family: String,
    /// Smallest size as a share of each balloon's `base_size`.
    #[prop(default = 0.7)]
    min_scale: f32,
    /// Shrink step, in layout units.
    #[prop(default = 0.5)]
    step: f32,
    /// Page shown first (0-based). Ignored when `current` is given.
    #[prop(default = 0)]
    initial_page: usize,
    /// Externally owned current page (0-based), to read or set the page from outside.
    current: Option<RwSignal<usize>>,
    /// Number of pages after the current one to prefetch.
    #[prop(default = 2)]
    prefetch: usize,
    /// Page width / height used until the image reports its size.
    #[prop(default = DEFAULT_PAGE_ASPECT)]
    page_aspect: f32,
    /// Largest pinch zoom of the page; 1 or less turns pinch zoom off.
    #[prop(default = DEFAULT_MAX_ZOOM)]
    max_zoom: f32,
    /// Width share of each side tap zone.
    #[prop(default = 0.15)]
    edge_zone: f32,
    /// Page transition length; 0 switches instantly.
    #[prop(default = DEFAULT_TRANSITION_MS)]
    transition_ms: u32,
    #[prop(default = MangaReaderColors::default())] colors: MangaReaderColors,
    /// Draw the balloon outline and fill (turn off when the page art already has clean blank
    /// balloons).
    #[prop(default = true)]
    draw_balloon_shapes: bool,
    /// Extra styles of the reader's root (size, margins, ...). It fills its parent by default.
    #[prop(default = Css::new().into())]
    style: Signal<Css>,
    /// Called with the new page index after the page changed.
    on_page_change: Option<Callback<usize>>,
    /// Called when the reader is moved forward from the last page.
    on_complete: Option<Callback<()>>,
    /// Called when the middle of the page is tapped.
    on_tap_center: Option<Callback<()>>,
    /// Called for each balloon whose text does not fit even at the minimum size.
    on_overflow: Option<Callback<BalloonOverflow>>,
    /// Called with `(index, error)` when a page image fails to load.
    on_page_error: Option<Callback<(usize, String)>>,
    /// Screen reader label of the page from `(page number, total)`; defaults to `"n/total"`.
    a11y_page_label: Option<Callback<(usize, usize), String>>,
    /// Accessibility identifier of the shown page.
    page_identifier: Option<String>,
    /// Accessibility identifier of the tap zone that goes to the next page.
    next_zone_identifier: Option<String>,
    /// Accessibility label of the next-page zone.
    next_zone_label: Option<String>,
    /// Accessibility identifier of the tap zone that goes to the previous page.
    prev_zone_identifier: Option<String>,
    /// Accessibility label of the previous-page zone.
    prev_zone_label: Option<String>,
    /// Balloon `n` (1-based reading order) gets the identifier `{prefix}{n}`.
    balloon_identifier_prefix: Option<String>,
) -> Element {
    let current = current.unwrap_or_else(|| signal(initial_page));
    let viewport = whisker::viewport().get_untracked();
    let size = signal((viewport.width, viewport.height));
    // Measured aspect ratios by page cache key.
    let aspects = signal(HashMap::<String, f32>::new());
    let total = computed(move || pages.get().len());
    let page = computed(move || {
        let list = pages.get();
        let index = current.get().min(list.len().saturating_sub(1));
        list.get(index).cloned()
    });
    let page_rect = computed(move || {
        let (width, height) = size.get();
        let aspect = page
            .get()
            .and_then(|p| aspects.with(|a| a.get(&p.cache_key).copied()))
            .unwrap_or(page_aspect);
        let r = contain_rect(width, height, aspect);
        (r.x, r.y, r.width, r.height)
    });

    // Prefetch the next pages whenever the page or the list changes.
    effect(move || {
        let list = pages.get();
        let urls: Vec<String> = prefetch_range(current.get(), list.len(), prefetch)
            .map(|i| list[i].url.clone())
            .collect();
        if !urls.is_empty() {
            whisker_image::prefetch(&urls, "");
        }
    });

    let slide = AnimationController::new(AnimConfig::ease_out(transition_ms.max(1)));
    slide.set_value(1.0);
    // Signed start offset of the incoming page, as a share of the width.
    let slide_from = signal(0.0_f32);
    let navigate: Rc<dyn Fn(NavAction)> = {
        let slide = slide.clone();
        Rc::new(move |action: NavAction| {
            if action == NavAction::Center {
                if let Some(callback) = on_tap_center {
                    callback.run(());
                }
                return;
            }
            match nav_step(current.get_untracked(), total.get_untracked(), action) {
                Step::Page(index) => {
                    // The incoming page comes from the side it lies on.
                    let next_on_left = direction == ReadingDirection::Rtl;
                    let from_left = (action == NavAction::Next) == next_on_left;
                    slide_from.set(if from_left {
                        -SLIDE_DISTANCE
                    } else {
                        SLIDE_DISTANCE
                    });
                    current.set(index);
                    if transition_ms == 0 {
                        slide.set_value(1.0);
                    } else {
                        slide.set_value(0.0);
                        slide.forward();
                    }
                    if let Some(callback) = on_page_change {
                        callback.run(index);
                    }
                }
                Step::Complete => {
                    if let Some(callback) = on_complete {
                        callback.run(());
                    }
                }
                Step::Stay => {}
            }
        })
    };

    let items = computed(move || {
        let Some(_) = page.get() else {
            return Vec::new();
        };
        let number = current.get().min(total.get().saturating_sub(1)) + 1;
        let (x, y, width, height) = page_rect.get();
        let image = Rect {
            x,
            y,
            width,
            height,
        };
        let texts = dialogue.get();
        let mut on_page: Vec<BalloonMeta> = balloons
            .get()
            .into_iter()
            .filter(|b| b.page == number)
            .collect();
        on_page.sort_by_key(|b| b.order);
        on_page
            .into_iter()
            .enumerate()
            .map(|(i, meta)| {
                let text = texts.get(&meta.id).cloned().unwrap_or_default();
                let writing = meta.writing.resolve(writing);
                let rect = place(meta.rect, image);
                let area = TextBox::inside(meta.shape, rect.width, rect.height);
                let fit = fit_font_size(&text, area, writing, meta.base_size, min_scale, step);
                let key = format!(
                    "{}:{}:{:.1}:{:.1}:{:.1}:{:.1}:{:.2}:{}",
                    number, meta.id, rect.x, rect.y, rect.width, rect.height, fit.font_size, text
                );
                BalloonItem {
                    key,
                    id: meta.id,
                    page: number,
                    number: i + 1,
                    text,
                    speaker: meta.speaker,
                    writing,
                    shape: meta.shape,
                    rect,
                    area,
                    fit,
                }
            })
            .collect::<Vec<_>>()
    });

    let page_label = computed(move || {
        let count = total.get();
        let number = (current.get().min(count.saturating_sub(1))) + 1;
        match a11y_page_label {
            Some(callback) => callback.run((number, count)),
            None => format!("{number}/{count}"),
        }
    });
    let page_accessibility = {
        let identifier = page_identifier.clone();
        computed(move || {
            let mut a11y = Accessibility::new()
                .label(page_label.get())
                .role(AccessibilityRole::Image);
            if let Some(identifier) = &identifier {
                a11y = a11y.identifier(identifier.clone());
            }
            a11y
        })
    };
    let zone_accessibility = |identifier: Option<String>, label: Option<String>| {
        let mut a11y = Accessibility::new();
        if identifier.is_none() && label.is_none() {
            return a11y.hidden(true);
        }
        a11y = a11y.role(AccessibilityRole::Button);
        if let Some(identifier) = identifier {
            a11y = a11y.identifier(identifier);
        }
        if let Some(label) = label {
            a11y = a11y.label(label);
        }
        a11y
    };
    let next_a11y = zone_accessibility(next_zone_identifier.clone(), next_zone_label.clone());
    let prev_a11y = zone_accessibility(prev_zone_identifier.clone(), prev_zone_label.clone());
    let (left_a11y, right_a11y) = match direction {
        ReadingDirection::Rtl => (next_a11y, prev_a11y),
        ReadingDirection::Ltr => (prev_a11y, next_a11y),
    };

    let src = computed(move || page.get().map(|p| p.url).unwrap_or_default());
    // URL of the last page image that finished loading. The balloons wait for it so they
    // appear together with the image instead of before it.
    let loaded_src = signal(None::<String>);
    let balloon_fade = AnimationController::new(AnimConfig::ease_out(BALLOON_FADE_MS));
    balloon_fade.set_value(0.0);
    let balloon_value = balloon_fade.value();
    let ready = computed(move || {
        let src = src.get();
        loaded_src.with(|l| balloons_ready(&src, l.as_deref()))
    });
    {
        let balloon_fade = balloon_fade.clone();
        effect(move || {
            if ready.get() {
                balloon_fade.animate_to(1.0);
            } else {
                balloon_fade.set_value(0.0);
            }
        });
    }
    let on_load = move |event: ImageEvent| {
        // The host drops the request of a replaced `src`, so this load is the shown page.
        let shown = src.get_untracked();
        if loaded_src.with_untracked(|l| l.as_deref() != Some(shown.as_str())) {
            loaded_src.set(Some(shown));
        }
        let (w, h) = (event.detail.width as f32, event.detail.height as f32);
        if w > 0.0
            && h > 0.0
            && let Some(p) = page.get_untracked()
        {
            let aspect = w / h;
            if aspects.with_untracked(|a| a.get(&p.cache_key).copied()) != Some(aspect) {
                aspects.update(|a| {
                    a.insert(p.cache_key, aspect);
                });
            }
        }
    };
    let on_error = move |event: ImageEvent| {
        if let Some(callback) = on_page_error {
            callback.run((current.get_untracked(), event.error().to_string()));
        }
    };

    let root_style = computed(move || {
        css!(
            flex_grow: 1.0,
            position: PositionKind::Relative,
            background_color: colors.background,
        )
        .overflow(Overflow::Hidden)
        .merge(style.get())
    });
    let slide_value = slide.value();
    let stage_style = computed(move || {
        let v = slide_value.get();
        let offset = slide_from.get() * (1.0 - v) * size.get().0;
        fill()
            .opacity(0.4 + 0.6 * v)
            .transform(Transform::new().push(TransformFn::TranslateX(px(offset).into())))
    });

    // Pinch zoom and pan. Touch points arrive in surface coordinates; `origin` is the reader's
    // top-left corner in those coordinates.
    let zoomable = max_zoom > 1.0;
    let zoom = signal(Zoom::IDENTITY);
    let origin = signal((0.0_f32, 0.0_f32));
    // (zoom, midpoint, finger distance) when the current pinch started.
    let pinch = signal(None::<(Zoom, (f32, f32), f32)>);
    // (zoom, finger point) when the current one-finger pan started.
    let pan = signal(None::<(Zoom, (f32, f32))>);
    // Set once the current touch zoomed or panned, so it neither taps nor swipes.
    let gestured = signal(false);
    // A new page starts fitted.
    effect(move || {
        let _ = current.get();
        if zoom.get_untracked() != Zoom::IDENTITY {
            zoom.set(Zoom::IDENTITY);
        }
    });
    let local = move |touch: &whisker::event::Touch| {
        let (ox, oy) = origin.get_untracked();
        (touch.page_x as f32 - ox, touch.page_y as f32 - oy)
    };
    let start_pinch = move |a: (f32, f32), b: (f32, f32)| {
        let (distance, mid) = span(a, b);
        pinch.set(Some((zoom.get_untracked(), mid, distance)));
        pan.set(None);
    };

    // Swipe tracking on the root; taps on the zones still fire for short touches.
    let touch_start = signal(None::<(f64, f64)>);
    let on_touchstart = move |event: TouchEvent| {
        if let Some(s) = event.size {
            let next = (s.width as f32, s.height as f32);
            if next.0 > 0.0 && size.get_untracked() != next {
                size.set(next);
            }
        }
        if let Some(offset) = event.offset {
            origin.set((
                (event.detail.x - offset.x) as f32,
                (event.detail.y - offset.y) as f32,
            ));
        }
        if zoomable && event.touches.len() >= 2 {
            // A second finger: the touch becomes a pinch.
            touch_start.set(None);
            gestured.set(true);
            start_pinch(local(&event.touches[0]), local(&event.touches[1]));
            return;
        }
        gestured.set(false);
        pinch.set(None);
        if zoom.get_untracked().is_zoomed() {
            // On an enlarged page one finger pans instead of swiping.
            touch_start.set(None);
            let point = event.touches.first().map(local).unwrap_or_else(|| {
                let (ox, oy) = origin.get_untracked();
                (event.detail.x as f32 - ox, event.detail.y as f32 - oy)
            });
            pan.set(Some((zoom.get_untracked(), point)));
        } else {
            pan.set(None);
            touch_start.set(Some((event.detail.x, event.detail.y)));
        }
    };
    let on_touchmove = move |event: TouchEvent| {
        if !zoomable {
            return;
        }
        if event.touches.len() >= 2 {
            let (a, b) = (local(&event.touches[0]), local(&event.touches[1]));
            let Some((from, mid0, distance0)) = pinch.get_untracked() else {
                touch_start.set(None);
                gestured.set(true);
                start_pinch(a, b);
                return;
            };
            let (distance, mid) = span(a, b);
            zoom.set(from.pinch(
                mid0,
                distance0,
                mid,
                distance,
                size.get_untracked(),
                max_zoom,
            ));
        } else if let (Some((from, start)), Some(touch)) =
            (pan.get_untracked(), event.touches.first())
        {
            let point = local(touch);
            let (dx, dy) = (point.0 - start.0, point.1 - start.1);
            if !gestured.get_untracked() && dx.hypot(dy) < PAN_SLOP {
                return;
            }
            gestured.set(true);
            zoom.set(from.pan(dx, dy, size.get_untracked(), max_zoom));
        }
    };
    let on_touchend = {
        let navigate = Rc::clone(&navigate);
        move |event: TouchEvent| {
            if pinch.get_untracked().is_some() {
                pinch.set(None);
                // One finger left on an enlarged page keeps panning from where it is.
                match event.touches.first() {
                    Some(touch) if zoom.get_untracked().is_zoomed() => {
                        pan.set(Some((zoom.get_untracked(), local(touch))));
                    }
                    _ => pan.set(None),
                }
            }
            if event.touches.is_empty() {
                pan.set(None);
                let settled = zoom.get_untracked().settled();
                if settled != zoom.get_untracked() {
                    zoom.set(settled);
                }
            }
            if let Some((x, y)) = touch_start.get_untracked() {
                touch_start.set(None);
                if gestured.get_untracked() {
                    return;
                }
                let (dx, dy) = ((event.detail.x - x) as f32, (event.detail.y - y) as f32);
                if let Some(action) = swipe_action(dx, dy, direction) {
                    navigate(action);
                }
            }
        }
    };
    let on_touchcancel = move |_: TouchEvent| {
        touch_start.set(None);
        pinch.set(None);
        pan.set(None);
        let settled = zoom.get_untracked().settled();
        if settled != zoom.get_untracked() {
            zoom.set(settled);
        }
    };

    let zone_tap = |zone: Zone| {
        let navigate = Rc::clone(&navigate);
        move |_: TouchEvent| {
            // The end of a pinch or pan is not a tap.
            if !gestured.get_untracked() {
                navigate(zone_action(zone, direction));
            }
        }
    };
    let (tap_left, tap_center, tap_right) = (
        zone_tap(Zone::Left),
        zone_tap(Zone::Center),
        zone_tap(Zone::Right),
    );
    let edge = edge_zone.clamp(0.0, 0.5) * 100.0;
    let left_style = css!(
        position: PositionKind::Absolute,
        left: px(0),
        top: px(0),
        bottom: px(0),
        width: percent(edge),
    );
    let right_style = css!(
        position: PositionKind::Absolute,
        right: px(0),
        top: px(0),
        bottom: px(0),
        width: percent(edge),
    );
    let center_style = css!(
        position: PositionKind::Absolute,
        left: percent(edge),
        right: percent(edge),
        top: px(0),
        bottom: px(0),
    );
    let image_style = computed(move || {
        let (x, y, width, height) = page_rect.get();
        absolute(Rect {
            x,
            y,
            width,
            height,
        })
    });

    let zoom_style = computed(move || {
        let z = zoom.get();
        fill()
            .transform_origin(Position::Keyword(PositionKeyword::Center))
            .transform(
                Transform::new()
                    .push(TransformFn::Translate(px(z.x).into(), px(z.y).into()))
                    .push(TransformFn::Scale(z.scale.into(), z.scale.into())),
            )
    });

    let balloon_layer_style = computed(move || {
        fill()
            .opacity(balloon_value.get())
            .merge(css!(pointer_events: PointerEvents::None))
    });

    let prefix = balloon_identifier_prefix.clone();
    let family = font_family.clone();
    // The controllers live as long as the reader.
    let _keep = StoredValue::new((slide, balloon_fade));

    let element = render! {
        View(
            style: root_style,
            on_touchstart: on_touchstart,
            on_touchmove: on_touchmove,
            on_touchend: on_touchend,
            on_touchcancel: on_touchcancel,
        ) {
            View(style: zoom_style) {
            View(style: stage_style) {
                View(style: image_style, accessibility: page_accessibility) {
                    Image(
                        src: src,
                        mode: ImageMode::AspectFit,
                        style: fill(),
                        on_load: on_load,
                        on_error: on_error,
                    )
                }
                View(style: balloon_layer_style) {
                ForEach(
                    each: move || if ready.get() { items.get() } else { Vec::new() },
                    key: |item: &BalloonItem| item.key.clone(),
                    children: move |item: ReadSignal<BalloonItem>| {
                        let item = item.get_untracked();
                        if !item.fit.fits && let Some(callback) = on_overflow {
                            callback.run(BalloonOverflow {
                                id: item.id.clone(),
                                page: item.page,
                                font_size: item.fit.font_size,
                                box_width: item.area.width,
                                box_height: item.area.height,
                            });
                        }
                        let style = balloon_style(&item, colors, draw_balloon_shapes);
                        let a11y = balloon_accessibility(&item, prefix.as_deref());
                        let content = balloon_text(&item, &family, colors.text);
                        render! {
                            View(style: style, accessibility: a11y) {
                                {content}
                            }
                        }
                    },
                )
                }
            }
            }
            View(style: left_style, accessibility: left_a11y, on_tap: tap_left)
            View(style: center_style, accessibility: Accessibility::new().hidden(true), on_tap: tap_center)
            View(style: right_style, accessibility: right_a11y, on_tap: tap_right)
        }
    };
    whisker::runtime::view::observe_layout(
        element,
        Box::new(move |layout| {
            let rect = layout.geometry.border_box;
            let next = (rect.width, rect.height);
            if next.0 > 0.0 && size.get_untracked() != next {
                size.set(next);
            }
        }),
    );
    element
}

#[cfg(test)]
mod tests {
    use super::balloons_ready;

    #[test]
    fn balloons_wait_for_their_page_image() {
        assert!(!balloons_ready("p1.png", None));
        assert!(!balloons_ready("p2.png", Some("p1.png")));
        assert!(balloons_ready("p2.png", Some("p2.png")));
        assert!(!balloons_ready("", Some("")));
    }
}
