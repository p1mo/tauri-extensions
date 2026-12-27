//! Axis-aligned rectangles in logical pixels.

/// A rectangle. `width` and `height` are never negative after [`Rect::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// Zero-size rectangle at the origin.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    /// Construct a rectangle, clamping negative sizes to zero.
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width: width.max(0.0),
            height: height.max(0.0),
        }
    }

    /// Inclusive of the left/top edges and exclusive of the right/bottom edges.
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    /// Intersection, or `None` when the result has no area.
    pub fn intersect(self, other: Self) -> Option<Self> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.width).min(other.x + other.width);
        let y1 = (self.y + self.height).min(other.y + other.height);
        if x1 <= x0 || y1 <= y0 {
            None
        } else {
            Some(Self::new(x0, y0, x1 - x0, y1 - y0))
        }
    }

    pub(crate) fn subtract(self, hole: Self, out: &mut Vec<Self>) {
        let Some(cut) = self.intersect(hole) else {
            out.push(self);
            return;
        };
        let bottom = cut.y + cut.height;
        let right = cut.x + cut.width;
        for r in [
            Self::new(self.x, self.y, self.width, cut.y - self.y),
            Self::new(self.x, bottom, self.width, self.y + self.height - bottom),
            Self::new(self.x, cut.y, cut.x - self.x, cut.height),
            Self::new(right, cut.y, self.x + self.width - right, cut.height),
        ] {
            if r.width > 0. && r.height > 0. {
                out.push(r);
            }
        }
    }

    /// Shrink by padding. The result may be zero-sized.
    pub fn inset(self, left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self::new(
            self.x + left,
            self.y + top,
            self.width - left - right,
            self.height - top - bottom,
        )
    }

    /// Center point.
    pub fn center(self) -> (f32, f32) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }
}

impl Default for Rect {
    fn default() -> Self {
        Self::ZERO
    }
}
