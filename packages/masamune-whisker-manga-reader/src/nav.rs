//! Page geometry and navigation rules.

use crate::model::{NormalizedRect, ReadingDirection};

/// Rectangle in layout units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Where an image of `aspect` (width / height) is drawn when fitted ("contain") and centered in
/// a `width` x `height` container.
pub fn contain_rect(width: f32, height: f32, aspect: f32) -> Rect {
    if width <= 0.0 || height <= 0.0 || !aspect.is_finite() || aspect <= 0.0 {
        return Rect {
            x: 0.0,
            y: 0.0,
            width: width.max(0.0),
            height: height.max(0.0),
        };
    }
    if width / height > aspect {
        // Pillarbox: full height.
        let w = height * aspect;
        Rect {
            x: (width - w) / 2.0,
            y: 0.0,
            width: w,
            height,
        }
    } else {
        // Letterbox: full width.
        let h = width / aspect;
        Rect {
            x: 0.0,
            y: (height - h) / 2.0,
            width,
            height: h,
        }
    }
}

/// `rect` (normalized to the page image) placed on the displayed `image` rectangle.
pub fn place(rect: NormalizedRect, image: Rect) -> Rect {
    Rect {
        x: image.x + rect.x * image.width,
        y: image.y + rect.y * image.height,
        width: rect.width * image.width,
        height: rect.height * image.height,
    }
}

/// Horizontal tap zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Left,
    Center,
    Right,
}

/// What a tap or swipe asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavAction {
    Next,
    Previous,
    Center,
}

/// The zone at `x` in a container `width` wide whose side zones are `edge` (fraction) wide.
pub fn zone_at(x: f32, width: f32, edge: f32) -> Zone {
    if width <= 0.0 {
        return Zone::Center;
    }
    let fraction = x / width;
    if fraction < edge {
        Zone::Left
    } else if fraction > 1.0 - edge {
        Zone::Right
    } else {
        Zone::Center
    }
}

/// The side whose tap zone goes to the next page: left for right-bound books, right otherwise.
pub fn next_zone(direction: ReadingDirection) -> Zone {
    match direction {
        ReadingDirection::Rtl => Zone::Left,
        ReadingDirection::Ltr => Zone::Right,
    }
}

/// What tapping `zone` does.
pub fn zone_action(zone: Zone, direction: ReadingDirection) -> NavAction {
    if zone == Zone::Center {
        NavAction::Center
    } else if zone == next_zone(direction) {
        NavAction::Next
    } else {
        NavAction::Previous
    }
}

/// Minimum horizontal travel of a swipe, in layout units.
pub const SWIPE_DISTANCE: f32 = 40.0;

/// What a horizontal drag of `dx` (positive = to the right) and `dy` does, if anything.
///
/// Pages are pulled in from the side they lie on: right-bound books advance with a swipe to the
/// right, left-bound books with a swipe to the left. Mostly vertical drags are ignored.
pub fn swipe_action(dx: f32, dy: f32, direction: ReadingDirection) -> Option<NavAction> {
    if dx.abs() < SWIPE_DISTANCE || dx.abs() < dy.abs() {
        return None;
    }
    let to_right = dx > 0.0;
    Some(match (direction, to_right) {
        (ReadingDirection::Rtl, true) | (ReadingDirection::Ltr, false) => NavAction::Next,
        _ => NavAction::Previous,
    })
}

/// Result of moving from page `current` (0-based) of `total`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Show this page (0-based).
    Page(usize),
    /// Moved past the last page.
    Complete,
    /// Already at the first page; nothing happens.
    Stay,
}

/// Applies `action` (`Next` or `Previous`) to page `current` of `total`. Never wraps around.
pub fn step(current: usize, total: usize, action: NavAction) -> Step {
    match action {
        NavAction::Next if current + 1 >= total => Step::Complete,
        NavAction::Next => Step::Page(current + 1),
        NavAction::Previous if current == 0 || total == 0 => Step::Stay,
        NavAction::Previous => Step::Page((current - 1).min(total - 1)),
        NavAction::Center => Step::Stay,
    }
}

/// Indexes (0-based) of the pages after `current` to prefetch.
pub fn prefetch_range(current: usize, total: usize, count: usize) -> std::ops::Range<usize> {
    let start = (current + 1).min(total);
    start..(start + count).min(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contain_letterboxes_the_short_edge() {
        // A 2:3 page on a 390 x 844 screen: full width, centered vertically.
        let r = contain_rect(390.0, 844.0, 2.0 / 3.0);
        assert_eq!(r.width, 390.0);
        assert!((r.height - 585.0).abs() < 1e-3);
        assert!((r.y - 129.5).abs() < 1e-3);
        // On a wide container: full height, centered horizontally.
        let r = contain_rect(1000.0, 600.0, 2.0 / 3.0);
        assert_eq!(r.height, 600.0);
        assert!((r.width - 400.0).abs() < 1e-3);
        assert!((r.x - 300.0).abs() < 1e-3);
    }

    #[test]
    fn balloons_follow_the_displayed_image() {
        let image = Rect {
            x: 0.0,
            y: 100.0,
            width: 400.0,
            height: 600.0,
        };
        let r = place(NormalizedRect::new(0.5, 0.25, 0.25, 0.1), image);
        assert_eq!(
            r,
            Rect {
                x: 200.0,
                y: 250.0,
                width: 100.0,
                height: 60.0
            }
        );
    }

    #[test]
    fn next_zone_follows_the_binding() {
        assert_eq!(zone_at(10.0, 400.0, 0.15), Zone::Left);
        assert_eq!(zone_at(200.0, 400.0, 0.15), Zone::Center);
        assert_eq!(zone_at(390.0, 400.0, 0.15), Zone::Right);
        assert_eq!(
            zone_action(Zone::Left, ReadingDirection::Rtl),
            NavAction::Next
        );
        assert_eq!(
            zone_action(Zone::Right, ReadingDirection::Rtl),
            NavAction::Previous
        );
        assert_eq!(
            zone_action(Zone::Right, ReadingDirection::Ltr),
            NavAction::Next
        );
        assert_eq!(
            zone_action(Zone::Left, ReadingDirection::Ltr),
            NavAction::Previous
        );
        assert_eq!(
            zone_action(Zone::Center, ReadingDirection::Ltr),
            NavAction::Center
        );
    }

    #[test]
    fn swipes_follow_the_binding() {
        let rtl = ReadingDirection::Rtl;
        let ltr = ReadingDirection::Ltr;
        assert_eq!(swipe_action(80.0, 5.0, rtl), Some(NavAction::Next));
        assert_eq!(swipe_action(-80.0, 5.0, rtl), Some(NavAction::Previous));
        assert_eq!(swipe_action(-80.0, 5.0, ltr), Some(NavAction::Next));
        assert_eq!(swipe_action(20.0, 0.0, ltr), None);
        assert_eq!(swipe_action(60.0, 90.0, ltr), None);
    }

    #[test]
    fn stepping_never_wraps() {
        assert_eq!(step(0, 8, NavAction::Next), Step::Page(1));
        assert_eq!(step(7, 8, NavAction::Next), Step::Complete);
        assert_eq!(step(0, 8, NavAction::Previous), Step::Stay);
        assert_eq!(step(3, 8, NavAction::Previous), Step::Page(2));
        assert_eq!(step(0, 0, NavAction::Next), Step::Complete);
    }

    #[test]
    fn prefetch_stops_at_the_last_page() {
        assert_eq!(prefetch_range(0, 8, 2), 1..3);
        assert_eq!(prefetch_range(6, 8, 2), 7..8);
        assert_eq!(prefetch_range(7, 8, 2), 8..8);
    }
}
