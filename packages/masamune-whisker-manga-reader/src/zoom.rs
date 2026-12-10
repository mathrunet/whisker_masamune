//! Pinch zoom and pan of the shown page.
//!
//! The page is drawn with `transform: translate(x, y) scale(scale)` around the center of the
//! reader. Points are in the reader's own coordinates (top-left origin, layout units).

/// Smallest zoom: the page fits the reader.
pub const MIN_ZOOM: f32 = 1.0;
/// Default largest zoom of [`MangaReader`](crate::MangaReader).
pub const DEFAULT_MAX_ZOOM: f32 = 3.0;
/// A pinch released below this scale returns to the fitted page.
pub const ZOOM_SNAP: f32 = 1.05;
/// Travel in layout units after which a one-finger touch on a zoomed page is a pan, not a tap.
pub const PAN_SLOP: f32 = 8.0;

/// Scale and translation of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zoom {
    /// Scale around the center of the reader (1 = fitted).
    pub scale: f32,
    /// Horizontal translation in layout units.
    pub x: f32,
    /// Vertical translation in layout units.
    pub y: f32,
}

impl Default for Zoom {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Zoom {
    /// The fitted page.
    pub const IDENTITY: Zoom = Zoom {
        scale: MIN_ZOOM,
        x: 0.0,
        y: 0.0,
    };

    /// Whether the page is enlarged.
    pub fn is_zoomed(&self) -> bool {
        self.scale > MIN_ZOOM + 0.001
    }

    /// Clamps the scale to `MIN_ZOOM..=max` and the translation so the enlarged page keeps
    /// covering the reader of `size` (no empty gap opens at an edge).
    pub fn clamped(self, size: (f32, f32), max: f32) -> Zoom {
        let scale = if self.scale.is_finite() {
            self.scale.clamp(MIN_ZOOM, max.max(MIN_ZOOM))
        } else {
            MIN_ZOOM
        };
        let limit_x = (scale - 1.0) * size.0.max(0.0) / 2.0;
        let limit_y = (scale - 1.0) * size.1.max(0.0) / 2.0;
        let bound = |v: f32, limit: f32| {
            if v.is_finite() {
                v.clamp(-limit, limit)
            } else {
                0.0
            }
        };
        Zoom {
            scale,
            x: bound(self.x, limit_x),
            y: bound(self.y, limit_y),
        }
    }

    /// The zoom while two fingers move: the scale follows the finger distance and the page
    /// point that was under the fingers' midpoint at the start stays under the midpoint.
    pub fn pinch(
        self,
        start_mid: (f32, f32),
        start_distance: f32,
        mid: (f32, f32),
        distance: f32,
        size: (f32, f32),
        max: f32,
    ) -> Zoom {
        if start_distance <= 0.0 || distance <= 0.0 {
            return self.clamped(size, max);
        }
        let scale = (self.scale * distance / start_distance).clamp(MIN_ZOOM, max.max(MIN_ZOOM));
        let center = (size.0 / 2.0, size.1 / 2.0);
        // Page point (relative to the center, unscaled) under the starting midpoint.
        let page_x = (start_mid.0 - center.0 - self.x) / self.scale;
        let page_y = (start_mid.1 - center.1 - self.y) / self.scale;
        Zoom {
            scale,
            x: mid.0 - center.0 - scale * page_x,
            y: mid.1 - center.1 - scale * page_y,
        }
        .clamped(size, max)
    }

    /// The zoom after one finger dragged by `(dx, dy)` from where this zoom was taken.
    pub fn pan(self, dx: f32, dy: f32, size: (f32, f32), max: f32) -> Zoom {
        Zoom {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
        .clamped(size, max)
    }

    /// The zoom kept after the fingers are lifted: a barely enlarged page returns to fitted.
    pub fn settled(self) -> Zoom {
        if self.scale < ZOOM_SNAP {
            Zoom::IDENTITY
        } else {
            self
        }
    }
}

/// Distance and midpoint of two points.
pub fn span(a: (f32, f32), b: (f32, f32)) -> (f32, (f32, f32)) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    (
        (dx * dx + dy * dy).sqrt(),
        ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f32, f32) = (400.0, 800.0);

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn spreading_fingers_enlarges_around_their_midpoint() {
        // Fingers 100 apart around (100, 200) spread to 200 apart: scale 2.
        let z = Zoom::IDENTITY.pinch((100.0, 200.0), 100.0, (100.0, 200.0), 200.0, SIZE, 3.0);
        assert!(close(z.scale, 2.0));
        // The page point under (100, 200) stays there: center + t + s * (p - center).
        let page = (100.0 - 200.0, 200.0 - 400.0);
        assert!(close(200.0 + z.x + z.scale * page.0, 100.0));
        assert!(close(400.0 + z.y + z.scale * page.1, 200.0));
    }

    #[test]
    fn scale_is_bounded() {
        let big = Zoom::IDENTITY.pinch((200.0, 400.0), 10.0, (200.0, 400.0), 1000.0, SIZE, 3.0);
        assert!(close(big.scale, 3.0));
        let small = Zoom::IDENTITY.pinch((200.0, 400.0), 100.0, (200.0, 400.0), 10.0, SIZE, 3.0);
        assert_eq!(small, Zoom::IDENTITY);
        // A max below 1 means no zoom.
        let none = Zoom::IDENTITY.pinch((200.0, 400.0), 10.0, (200.0, 400.0), 100.0, SIZE, 0.5);
        assert_eq!(none, Zoom::IDENTITY);
    }

    #[test]
    fn pan_keeps_the_page_covering_the_reader() {
        let z = Zoom {
            scale: 2.0,
            x: 0.0,
            y: 0.0,
        };
        let moved = z.pan(1000.0, -1000.0, SIZE, 3.0);
        assert!(close(moved.x, 200.0));
        assert!(close(moved.y, -400.0));
        // A fitted page does not move.
        assert_eq!(Zoom::IDENTITY.pan(50.0, 50.0, SIZE, 3.0), Zoom::IDENTITY);
    }

    #[test]
    fn small_zoom_snaps_back() {
        let z = Zoom {
            scale: 1.03,
            x: 3.0,
            y: 1.0,
        };
        assert_eq!(z.settled(), Zoom::IDENTITY);
        let kept = Zoom {
            scale: 1.5,
            x: 3.0,
            y: 1.0,
        };
        assert_eq!(kept.settled(), kept);
        assert!(!Zoom::IDENTITY.is_zoomed());
        assert!(kept.is_zoomed());
    }

    #[test]
    fn degenerate_input_does_not_produce_nan() {
        let z = Zoom::IDENTITY.pinch((0.0, 0.0), 0.0, (0.0, 0.0), 0.0, SIZE, 3.0);
        assert_eq!(z, Zoom::IDENTITY);
        let nan = Zoom {
            scale: f32::NAN,
            x: f32::NAN,
            y: 1.0,
        }
        .clamped(SIZE, 3.0);
        assert_eq!(nan, Zoom::IDENTITY);
    }

    #[test]
    fn span_measures_two_fingers() {
        let (d, mid) = span((0.0, 0.0), (30.0, 40.0));
        assert!(close(d, 50.0));
        assert_eq!(mid, (15.0, 20.0));
    }
}
