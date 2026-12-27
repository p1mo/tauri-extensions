//! Widget style and the mapping onto Taffy styles.

use taffy::prelude::*;
use taffy::{GridTemplateComponent, Overflow};

use crate::native::color::Color;

/// A size along one axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dim {
    /// Automatic / content sized.
    Auto,
    /// Absolute logical pixels.
    Px(f32),
    /// Fraction of the parent, `0.0..=1.0` (1.0 is 100%).
    Fraction(f32),
}

/// Absolute pixels.
pub fn px(value: f32) -> Dim {
    Dim::Px(value)
}

/// Fraction of the parent. Values outside 0..=1 are clamped.
pub fn fraction(value: f32) -> Dim {
    Dim::Fraction(value.clamp(0.0, 1.0))
}

/// Cross-axis alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Start.
    Start,
    /// Center.
    Center,
    /// End.
    End,
    /// Stretch.
    Stretch,
}

/// Main-axis distribution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    /// Pack at the start.
    Start,
    /// Center the group.
    Center,
    /// Pack at the end.
    End,
    /// Space between items.
    SpaceBetween,
}

/// Grid track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// Fixed pixels.
    Px(f32),
    /// Fractional track (`fr`).
    Fr(f32),
    /// Content-sized track.
    Auto,
    /// Minimum content.
    MinContent,
    /// Maximum content.
    MaxContent,
}

impl Track {
    /// Fixed pixel track.
    pub fn px(value: f32) -> Self {
        Self::Px(value)
    }

    /// `fr` track.
    pub fn fr(value: f32) -> Self {
        Self::Fr(value)
    }

    /// Automatic track.
    pub fn auto() -> Self {
        Self::Auto
    }
}

/// Four edges.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Edges {
    /// Top.
    pub top: f32,
    /// Right.
    pub right: f32,
    /// Bottom.
    pub bottom: f32,
    /// Left.
    pub left: f32,
}

impl Edges {
    /// Same value on every edge.
    pub fn all(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// Vertical then horizontal.
    pub fn xy(vertical: f32, horizontal: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }
}

/// Box style shared by every widget. Unset sizes mean auto.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxStyle {
    /// Preferred width.
    pub width: Option<Dim>,
    /// Preferred height.
    pub height: Option<Dim>,
    /// Minimum width.
    pub min_width: Option<Dim>,
    /// Minimum height.
    pub min_height: Option<Dim>,
    /// Maximum width.
    pub max_width: Option<Dim>,
    /// Maximum height.
    pub max_height: Option<Dim>,
    /// Padding inside the border.
    pub padding: Edges,
    /// Margin outside the border.
    pub margin: Edges,
    /// Border thickness.
    pub border: Edges,
    /// Gap between children on both axes.
    pub gap: f32,
    /// Override the vertical gap.
    pub row_gap: Option<f32>,
    /// Override the horizontal gap.
    pub column_gap: Option<f32>,
    /// Flex grow.
    pub grow: f32,
    /// Flex shrink.
    pub shrink: f32,
    /// Cross-axis alignment of children.
    pub align: Option<Align>,
    /// Main-axis distribution of children.
    pub justify: Option<Justify>,
    /// Fill. `None` draws nothing.
    pub background: Option<Color>,
    /// Foreground color for text.
    pub color: Color,
    /// Border color. Ignored when the border width is zero.
    pub border_color: Option<Color>,
    /// Corner radius in logical pixels.
    pub radius: f32,
    /// Font size in logical pixels.
    pub font_size: f32,
}

impl Default for BoxStyle {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            padding: Edges::default(),
            margin: Edges::default(),
            border: Edges::default(),
            gap: 0.0,
            row_gap: None,
            column_gap: None,
            grow: 0.0,
            shrink: 1.0,
            align: None,
            justify: None,
            background: None,
            color: Color::rgb(231, 236, 232),
            border_color: None,
            radius: 0.0,
            font_size: 16.0,
        }
    }
}

pub(crate) fn dimension(dim: Option<Dim>) -> Dimension {
    match dim {
        None | Some(Dim::Auto) => auto(),
        Some(Dim::Px(value)) => length(value),
        Some(Dim::Fraction(value)) => percent(value),
    }
}

pub(crate) fn length_auto(dim: Option<Dim>) -> LengthPercentageAuto {
    match dim {
        None | Some(Dim::Auto) => auto(),
        Some(Dim::Px(value)) => length(value),
        Some(Dim::Fraction(value)) => percent(value),
    }
}

fn align_items(align: Align) -> AlignItems {
    match align {
        Align::Start => AlignItems::FLEX_START,
        Align::Center => AlignItems::CENTER,
        Align::End => AlignItems::FLEX_END,
        Align::Stretch => AlignItems::STRETCH,
    }
}

fn justify(value: Justify) -> JustifyContent {
    match value {
        Justify::Start => JustifyContent::FLEX_START,
        Justify::Center => JustifyContent::CENTER,
        Justify::End => JustifyContent::FLEX_END,
        Justify::SpaceBetween => JustifyContent::SPACE_BETWEEN,
    }
}

pub(crate) fn track(track: Track) -> GridTemplateComponent<String> {
    match track {
        Track::Px(value) => length(value),
        Track::Fr(value) => fr(value),
        Track::Auto => auto(),
        Track::MinContent => min_content(),
        Track::MaxContent => max_content(),
    }
}

/// Kind tags the style converter understands.
#[derive(Clone, Debug)]
pub(crate) enum LayoutKind {
    Column,
    Row,
    Grid {
        columns: Vec<Track>,
        rows: Vec<Track>,
    },
    Block,
    Leaf,
    Button,
    Scroll,
}

#[allow(clippy::field_reassign_with_default)]
pub(crate) fn to_taffy(style: &BoxStyle, kind: &LayoutKind, root: bool) -> Style {
    let mut out = Style::default();
    out.display = match kind {
        LayoutKind::Grid { .. } => Display::Grid,
        LayoutKind::Block => Display::Block,
        _ => Display::Flex,
    };
    out.flex_direction = match kind {
        LayoutKind::Row | LayoutKind::Button => FlexDirection::Row,
        _ => FlexDirection::Column,
    };
    out.flex_grow = style.grow;
    out.flex_shrink = style.shrink;
    let mut width = style.width;
    let mut height = style.height;
    if root {
        if width.is_none() {
            width = Some(Dim::Fraction(1.0));
        }
        if height.is_none() {
            height = Some(Dim::Fraction(1.0));
        }
    }
    out.size = Size {
        width: dimension(width),
        height: dimension(height),
    };
    out.min_size = Size {
        width: length_auto(style.min_width),
        height: length_auto(style.min_height),
    };
    out.max_size = Size {
        width: length_auto(style.max_width),
        height: length_auto(style.max_height),
    };
    out.padding = Rect {
        left: length(style.padding.left),
        right: length(style.padding.right),
        top: length(style.padding.top),
        bottom: length(style.padding.bottom),
    };
    out.margin = Rect {
        left: length(style.margin.left),
        right: length(style.margin.right),
        top: length(style.margin.top),
        bottom: length(style.margin.bottom),
    };
    out.border = Rect {
        left: length(style.border.left),
        right: length(style.border.right),
        top: length(style.border.top),
        bottom: length(style.border.bottom),
    };
    out.gap = Size {
        width: length(style.column_gap.unwrap_or(style.gap)),
        height: length(style.row_gap.unwrap_or(style.gap)),
    };
    out.align_items = match (style.align, kind) {
        (Some(align), _) => align_items(align),
        (None, LayoutKind::Button) => AlignItems::CENTER,
        _ => AlignItems::STRETCH,
    };
    out.justify_content = match (style.justify, kind) {
        (Some(value), _) => justify(value),
        (None, LayoutKind::Button) => JustifyContent::CENTER,
        _ => JustifyContent::FLEX_START,
    };
    if let LayoutKind::Grid { columns, rows } = kind {
        out.grid_template_columns = columns.iter().copied().map(track).collect();
        if !rows.is_empty() {
            out.grid_template_rows = rows.iter().copied().map(track).collect();
        }
    }
    if matches!(kind, LayoutKind::Scroll) {
        out.overflow = taffy::Point {
            x: Overflow::Hidden,
            y: Overflow::Hidden,
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_taffy_child_keeps_size() {
        let mut tree: taffy::TaffyTree<()> = taffy::TaffyTree::new();
        let child = tree
            .new_leaf(Style {
                size: Size {
                    width: length(80.0),
                    height: length(20.0),
                },
                ..Style::default()
            })
            .unwrap();
        let root = tree
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    size: Size {
                        width: percent(1.0),
                        height: percent(1.0),
                    },
                    padding: Rect {
                        left: length(5.0),
                        right: length(5.0),
                        top: length(5.0),
                        bottom: length(5.0),
                    },
                    gap: Size {
                        width: length(0.0),
                        height: length(10.0),
                    },
                    ..Style::default()
                },
                &[child],
            )
            .unwrap();
        tree.compute_layout(
            root,
            Size {
                width: AvailableSpace::Definite(200.0),
                height: AvailableSpace::Definite(200.0),
            },
        )
        .unwrap();
        let layout = tree.layout(child).unwrap();
        assert!(
            layout.size.width > 70.0 && layout.size.height > 15.0,
            "{layout:?}"
        );
    }
}
