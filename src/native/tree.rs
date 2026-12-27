//! Mounted widget tree, Taffy layout, and input dispatch.

use std::collections::HashMap;
use std::sync::Arc;

use taffy::compute_leaf_layout;
use taffy::prelude::*;

use crate::error::{Error, Result};
use crate::native::color::Color;
use crate::native::geom::Rect;
use crate::native::style::{self, BoxStyle, LayoutKind};
use crate::native::text::{Constraint, TextEngine};
use crate::native::widget::{Click, Drag, El, ImageData, Key, Ui, Value};

#[derive(Clone)]
pub(crate) struct MeasureData {
    kind: MeasureKind,
}

#[derive(Clone)]
enum MeasureKind {
    Text {
        text: String,
        font_px: f32,
    },
    /// Text fields are sized by their placeholder, so typing does not resize them.
    Input {
        placeholder: String,
        font_px: f32,
    },
    Image {
        width: f32,
        height: f32,
    },
}

pub(crate) struct Node {
    pub id: Option<String>,
    pub taffy: NodeId,
    pub kind: LayoutKind,
    pub style: BoxStyle,
    pub text: Option<String>,
    pub placeholder: Option<String>,
    pub image: Option<ImageData>,
    pub children: Vec<usize>,
    pub parent: Option<usize>,
    pub on_click: Option<Click>,
    pub on_drag: Option<Drag>,
    pub chrome: Option<super::WindowAction>,
    pub focusable: bool,
    pub scroll_y: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct Geom {
    pub border: Rect,
    pub clip: Rect,
}

impl Default for Geom {
    fn default() -> Self {
        Self {
            border: Rect::ZERO,
            clip: Rect::ZERO,
        }
    }
}

/// Mounted interface. Prefer [`crate::native::NativeApp`] unless you are embedding the tree.
pub struct Interface {
    pub(crate) nodes: Vec<Node>,
    root: usize,
    taffy: TaffyTree<MeasureData>,
    keys: HashMap<String, usize>,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) background: Color,
    pub(crate) engine: Arc<TextEngine>,
    pub(crate) geoms: Vec<Geom>,
    hover: Option<usize>,
    pressed: Option<usize>,
    focus: Option<usize>,
    capture: Option<usize>,
    pointer: (f32, f32),
    pointer_down: bool,
    values: HashMap<String, Value>,
    close_requested: bool,
    layout_dirty: bool,
    geom_dirty: bool,
    link: Option<crate::bridge::Link>,
}

impl Interface {
    pub(crate) fn mount(
        root: El,
        width: f32,
        height: f32,
        background: Color,
        engine: Arc<TextEngine>,
    ) -> Result<Self> {
        let mut ui = Self {
            nodes: Vec::new(),
            root: 0,
            taffy: TaffyTree::new(),
            keys: HashMap::new(),
            width: width.max(1.0),
            height: height.max(1.0),
            background,
            engine,
            geoms: Vec::new(),
            hover: None,
            pressed: None,
            focus: None,
            capture: None,
            pointer: (0.0, 0.0),
            pointer_down: false,
            values: HashMap::new(),
            close_requested: false,
            layout_dirty: true,
            geom_dirty: true,
            link: None,
        };
        let (index, _) = ui.mount_el(root, true)?;
        ui.root = index;
        ui.ensure()?;
        Ok(ui)
    }

    fn mount_el(&mut self, mut el: El, root: bool) -> Result<(usize, NodeId)> {
        let mut child_indices = Vec::new();
        let mut child_ids = Vec::new();
        let children = std::mem::take(&mut el.children);
        for child in children {
            let (index, id) = self.mount_el(child, false)?;
            child_indices.push(index);
            child_ids.push(id);
        }
        let taffy_style = style::to_taffy(&el.style, &el.kind, root);
        let measure = measure_of(&el);
        let taffy_id = if let Some(measure) = measure {
            self.taffy
                .new_leaf_with_context(taffy_style, measure)
                .map_err(|err| Error::Layout(err.to_string()))?
        } else if child_ids.is_empty() {
            self.taffy
                .new_leaf(taffy_style)
                .map_err(|err| Error::Layout(err.to_string()))?
        } else {
            self.taffy
                .new_with_children(taffy_style, &child_ids)
                .map_err(|err| Error::Layout(err.to_string()))?
        };
        // Scroll content keeps its size and overflows instead of being squeezed.
        if matches!(el.kind, LayoutKind::Scroll) {
            for (&index, &id) in child_indices.iter().zip(&child_ids) {
                let mut child_style = self
                    .taffy
                    .style(id)
                    .map_err(|err| Error::Layout(err.to_string()))?
                    .clone();
                child_style.flex_shrink = 0.0;
                self.nodes[index].style.shrink = 0.0;
                self.taffy
                    .set_style(id, child_style)
                    .map_err(|err| Error::Layout(err.to_string()))?;
            }
        }
        let index = self.nodes.len();
        for child in &child_indices {
            self.nodes[*child].parent = Some(index);
        }
        if let Some(id) = &el.id {
            if self.keys.contains_key(id) {
                return Err(Error::Native(format!("duplicate widget id '{id}'")));
            }
            self.keys.insert(id.clone(), index);
        }
        self.nodes.push(Node {
            id: el.id,
            taffy: taffy_id,
            kind: el.kind,
            style: el.style,
            text: el.text,
            placeholder: el.placeholder,
            image: el.image,
            children: child_indices,
            parent: None,
            on_click: el.on_click,
            on_drag: el.on_drag,
            chrome: el.chrome,
            focusable: el.focusable,
            scroll_y: 0.0,
        });
        Ok((index, taffy_id))
    }

    pub(crate) fn attach(&mut self, link: crate::bridge::Link) {
        self.link = Some(link);
    }

    fn publish(&self, name: &str, payload: serde_json::Value) {
        if let Some(link) = &self.link {
            let _ = link.emit(name, payload);
        }
    }

    pub(crate) fn ensure(&mut self) -> Result<()> {
        if self.layout_dirty {
            self.compute()?;
            self.layout_dirty = false;
            self.geom_dirty = true;
        }
        if self.geom_dirty {
            self.recompute_geom();
            self.geom_dirty = false;
        }
        Ok(())
    }

    fn compute(&mut self) -> Result<()> {
        let root = self.nodes[self.root].taffy;
        let engine = Arc::clone(&self.engine);
        let space = Size {
            width: AvailableSpace::Definite(self.width),
            height: AvailableSpace::Definite(self.height),
        };
        self.taffy
            .compute_layout_with_measure(root, space, move |input, _node, ctx, style| {
                // Taffy leaves padding, border, and size limits to the leaf.
                compute_leaf_layout(
                    input,
                    style,
                    |_, _| 0.0,
                    |known, available| measure_content(&engine, known, available, ctx),
                )
            })
            .map_err(|err| Error::Layout(err.to_string()))?;
        Ok(())
    }

    fn recompute_geom(&mut self) {
        self.geoms = vec![Geom::default(); self.nodes.len()];
        let clip = Rect::new(0.0, 0.0, self.width, self.height);
        self.place(self.root, 0.0, 0.0, 0.0, clip);
    }

    fn place(
        &mut self,
        index: usize,
        parent_x: f32,
        parent_y: f32,
        parent_scroll: f32,
        clip: Rect,
    ) {
        let taffy_id = self.nodes[index].taffy;
        let layout = self
            .taffy
            .layout(taffy_id)
            .copied()
            .unwrap_or(taffy::Layout::new());
        let x = parent_x + layout.location.x;
        let y = parent_y + layout.location.y - parent_scroll;
        let border = Rect::new(x, y, layout.size.width, layout.size.height);
        let visible = clip.intersect(border).unwrap_or(Rect::ZERO);
        self.geoms[index] = Geom {
            border,
            clip: visible,
        };
        let scroll = if matches!(self.nodes[index].kind, LayoutKind::Scroll) {
            // A relayout may have shortened the content or grown the viewport.
            let offset = self.nodes[index].scroll_y.min(self.max_scroll(index));
            self.nodes[index].scroll_y = offset;
            offset
        } else {
            0.0
        };
        let child_clip = if matches!(self.nodes[index].kind, LayoutKind::Scroll) {
            visible
        } else {
            clip
        };
        let children = self.nodes[index].children.clone();
        for child in children {
            self.place(child, x, y, scroll, child_clip);
        }
    }

    pub(crate) fn root_index(&self) -> usize {
        self.root
    }

    pub(crate) fn pointer(&self) -> (f32, f32) {
        self.pointer
    }

    pub(crate) fn resize(&mut self, width: f32, height: f32) {
        self.width = width.max(1.0);
        self.height = height.max(1.0);
        self.layout_dirty = true;
    }

    pub(crate) fn rect_of(&mut self, id: &str) -> Result<Option<Rect>> {
        self.ensure()?;
        Ok(self.keys.get(id).map(|index| self.geoms[*index].border))
    }

    pub(crate) fn close_requested(&self) -> bool {
        self.close_requested
    }

    pub(crate) fn pointer_move(&mut self, x: f32, y: f32) -> Result<()> {
        self.ensure()?;
        let previous = self.pointer;
        self.pointer = (x, y);
        self.hover = self.hit(x, y);
        if self.pointer_down {
            if let Some(index) = self.capture {
                if let Some(handler) = self.nodes[index].on_drag.clone() {
                    let dx = x - previous.0;
                    let dy = y - previous.1;
                    handler(self, dx, dy);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn pointer_down(&mut self, x: f32, y: f32) -> Result<()> {
        self.ensure()?;
        self.pointer = (x, y);
        self.pointer_down = true;
        self.hover = self.hit(x, y);
        self.pressed = self.hover.map(|index| self.control_target(index));
        self.capture = self.pressed;
        self.focus = self
            .pressed
            .filter(|&index| self.nodes[index].focusable || self.is_text_input(index));
        Ok(())
    }

    pub(crate) fn pointer_up(&mut self, x: f32, y: f32) -> Result<()> {
        self.ensure()?;
        self.pointer = (x, y);
        self.hover = self.hit(x, y);
        let hit = self.hover.map(|index| self.control_target(index));
        self.pointer_down = false;
        self.capture = None;
        if let Some(pressed) = self.pressed.take() {
            if Some(pressed) == hit {
                self.activate(pressed);
            }
        }
        Ok(())
    }

    pub(crate) fn scroll_wheel(&mut self, x: f32, y: f32, dy: f32) -> Result<()> {
        self.ensure()?;
        let Some(mut index) = self.hit(x, y) else {
            return Ok(());
        };
        loop {
            if matches!(self.nodes[index].kind, LayoutKind::Scroll) {
                let max = self.max_scroll(index);
                let current = self.nodes[index].scroll_y;
                let next = (current + dy).clamp(0.0, max);
                // At either end, let an outer scroll container take the wheel.
                if next != current {
                    self.nodes[index].scroll_y = next;
                    self.geom_dirty = true;
                    self.ensure()?;
                    self.hover = self.hit(x, y);
                    return Ok(());
                }
            }
            match self.nodes[index].parent {
                Some(parent) => index = parent,
                None => return Ok(()),
            }
        }
    }

    pub(crate) fn key_down(&mut self, key: Key) -> Result<()> {
        self.ensure()?;
        match key {
            Key::Tab => {
                self.focus_next();
                return Ok(());
            }
            Key::Enter if self.focused_button().is_some() => {
                if let Some(index) = self.focus {
                    self.activate(index);
                }
                return Ok(());
            }
            Key::Char(' ')
                if self
                    .focused_button()
                    .is_some_and(|index| !self.is_text_input(index)) =>
            {
                if let Some(index) = self.focus {
                    self.activate(index);
                }
                return Ok(());
            }
            _ => {}
        }
        if let Some(index) = self.focus {
            if self.is_text_input(index) {
                self.edit_text(index, key);
            }
        }
        Ok(())
    }

    fn focus_next(&mut self) {
        let order = self.focus_order();
        if order.is_empty() {
            return;
        }
        let next = match self
            .focus
            .and_then(|current| order.iter().position(|i| *i == current))
        {
            Some(pos) => order[(pos + 1) % order.len()],
            None => order[0],
        };
        self.focus = Some(next);
    }

    fn focus_order(&self) -> Vec<usize> {
        let mut order = Vec::new();
        self.collect_focus(self.root, &mut order);
        order
    }

    fn collect_focus(&self, index: usize, order: &mut Vec<usize>) {
        if self.nodes[index].focusable || self.is_text_input(index) {
            order.push(index);
        }
        for child in &self.nodes[index].children {
            self.collect_focus(*child, order);
        }
    }

    fn focused_button(&self) -> Option<usize> {
        let index = self.focus?;
        if matches!(self.nodes[index].kind, LayoutKind::Button)
            || self.nodes[index].on_click.is_some()
        {
            Some(index)
        } else {
            None
        }
    }

    fn edit_text(&mut self, index: usize, key: Key) {
        let Some(text) = self.nodes[index].text.clone() else {
            return;
        };
        let mut next = text;
        match key {
            Key::Char(ch) if !ch.is_control() => next.push(ch),
            Key::Backspace => {
                next.pop();
            }
            _ => return,
        }
        self.nodes[index].text = Some(next);
    }

    fn activate(&mut self, index: usize) {
        let widget = self.nodes[index].id.clone().unwrap_or_default();
        self.publish("click", serde_json::json!({ "widget": widget }));
        let mut cursor = Some(index);
        while let Some(current) = cursor {
            if let Some(handler) = self.nodes[current].on_click.clone() {
                handler(self);
                return;
            }
            cursor = self.nodes[current].parent;
        }
    }

    fn is_ancestor(&self, ancestor: usize, mut index: usize) -> bool {
        while let Some(parent) = self.nodes[index].parent {
            if parent == ancestor {
                return true;
            }
            index = parent;
        }
        false
    }

    fn control_target(&self, index: usize) -> usize {
        let mut cursor = index;
        loop {
            let node = &self.nodes[cursor];
            if node.focusable
                || node.on_drag.is_some()
                || matches!(node.kind, LayoutKind::Button)
                || self.is_text_input(cursor)
            {
                return cursor;
            }
            match self.nodes[cursor].parent {
                Some(parent) => cursor = parent,
                None => return index,
            }
        }
    }

    fn is_text_input(&self, index: usize) -> bool {
        self.nodes[index].placeholder.is_some()
    }

    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.hit_node(self.root, x, y)
    }

    fn hit_node(&self, index: usize, x: f32, y: f32) -> Option<usize> {
        let geom = self.geoms.get(index).copied()?;
        if geom.clip.width <= 0.0 || geom.clip.height <= 0.0 || !geom.clip.contains(x, y) {
            return None;
        }
        for child in self.nodes[index].children.iter().rev() {
            if let Some(hit) = self.hit_node(*child, x, y) {
                return Some(hit);
            }
        }
        Some(index)
    }

    fn max_scroll(&self, index: usize) -> f32 {
        let viewport = self.geoms[index].border.height;
        let mut bottom = 0.0f32;
        for child in &self.nodes[index].children {
            let layout = self
                .taffy
                .layout(self.nodes[*child].taffy)
                .copied()
                .unwrap_or(taffy::Layout::new());
            let margin = self.nodes[*child].style.margin.bottom;
            bottom = bottom.max(layout.location.y + layout.size.height + margin);
        }
        let style = &self.nodes[index].style;
        (bottom + style.padding.bottom + style.border.bottom - viewport).max(0.0)
    }

    fn sync_measure(&mut self, index: usize, text: &str) {
        let font_px = self.nodes[index].style.font_size;
        let data = MeasureData {
            kind: MeasureKind::Text {
                text: text.to_string(),
                font_px,
            },
        };
        let taffy_id = self.nodes[index].taffy;
        let _ = self.taffy.set_node_context(taffy_id, Some(data));
        let _ = self.taffy.mark_dirty(taffy_id);
        self.layout_dirty = true;
    }

    fn set_text_index(&mut self, index: usize, text: &str) -> Result<()> {
        if self.nodes[index].placeholder.is_some() {
            self.nodes[index].text = Some(text.to_string());
            return Ok(());
        }
        if matches!(self.nodes[index].kind, LayoutKind::Leaf) && self.nodes[index].text.is_some() {
            self.nodes[index].text = Some(text.to_string());
            self.sync_measure(index, text);
            return Ok(());
        }
        if matches!(self.nodes[index].kind, LayoutKind::Button) {
            if let Some(child) = self.first_text(index) {
                return self.set_text_index(child, text);
            }
        }
        Err(Error::WidgetNotFound(
            self.nodes[index]
                .id
                .clone()
                .unwrap_or_else(|| format!("#{index}")),
        ))
    }

    fn first_text(&self, index: usize) -> Option<usize> {
        for child in &self.nodes[index].children {
            if self.nodes[*child].text.is_some() && self.nodes[*child].image.is_none() {
                return Some(*child);
            }
            if let Some(found) = self.first_text(*child) {
                return Some(found);
            }
        }
        None
    }

    pub(crate) fn is_pressed(&self, index: usize) -> bool {
        self.pressed == Some(index)
            || self
                .pressed
                .is_some_and(|pressed| self.is_ancestor(index, pressed))
    }

    pub(crate) fn is_hover(&self, index: usize) -> bool {
        self.hover == Some(index)
            || self
                .hover
                .is_some_and(|hover| self.is_ancestor(index, hover))
    }

    pub(crate) fn is_focused(&self, index: usize) -> bool {
        self.focus == Some(index)
    }
}

impl Ui for Interface {
    fn set_text(&mut self, id: &str, text: &str) -> Result<()> {
        let index = *self
            .keys
            .get(id)
            .ok_or_else(|| Error::WidgetNotFound(id.to_string()))?;
        self.set_text_index(index, text)
    }

    fn text(&self, id: &str) -> Option<&str> {
        let index = *self.keys.get(id)?;
        if let Some(text) = self.nodes[index].text.as_deref() {
            return Some(text);
        }
        if matches!(self.nodes[index].kind, LayoutKind::Button) {
            return self
                .first_text(index)
                .and_then(|child| self.nodes[child].text.as_deref());
        }
        None
    }

    fn set_value(&mut self, key: &str, value: Value) {
        self.values.insert(key.to_string(), value);
    }

    fn value(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    fn close(&mut self) {
        self.close_requested = true;
    }

    fn emit(&mut self, name: &str, payload: serde_json::Value) -> Result<()> {
        self.link
            .as_ref()
            .ok_or_else(|| Error::Native("this widget is not attached to a session".into()))?
            .emit(name, payload)
    }

    fn open_webview(&mut self, config: crate::windows::WindowConfig) -> Result<()> {
        self.link
            .as_ref()
            .ok_or_else(|| Error::Native("this widget is not attached to a session".into()))?
            .open_webview(config)
    }

    fn open_native(&mut self, scene: &str, config: crate::windows::WindowConfig) -> Result<()> {
        self.link
            .as_ref()
            .ok_or_else(|| Error::Native("this widget is not attached to a session".into()))?
            .open_native(scene, config)
    }
}

fn measure_of(el: &El) -> Option<MeasureData> {
    let font_px = el.style.font_size;
    let kind = if let Some(image) = &el.image {
        MeasureKind::Image {
            width: image.width,
            height: image.height,
        }
    } else if let Some(placeholder) = &el.placeholder {
        MeasureKind::Input {
            placeholder: placeholder.clone(),
            font_px,
        }
    } else {
        MeasureKind::Text {
            text: el.text.clone()?,
            font_px,
        }
    };
    Some(MeasureData { kind })
}

/// Content-box size of a leaf.
fn measure_content(
    engine: &TextEngine,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
    ctx: Option<&mut MeasureData>,
) -> Size<f32> {
    let (width, height) = match ctx.map(|ctx| &ctx.kind) {
        None => (0.0, 0.0),
        Some(MeasureKind::Image { width, height }) => (*width, *height),
        Some(MeasureKind::Input {
            placeholder,
            font_px,
        }) => {
            let (width, height) = engine.measure(placeholder, *font_px, Constraint::Max);
            let width = match available.width {
                AvailableSpace::Definite(limit) => width.min(limit),
                AvailableSpace::MinContent => 0.0,
                AvailableSpace::MaxContent => width,
            };
            (width, height)
        }
        Some(MeasureKind::Text { text, font_px }) => {
            let constraint = match (known.width, available.width) {
                (Some(width), _) | (None, AvailableSpace::Definite(width)) => {
                    Constraint::Definite(width)
                }
                (None, AvailableSpace::MinContent) => Constraint::Min,
                (None, AvailableSpace::MaxContent) => Constraint::Max,
            };
            engine.measure(text, *font_px, constraint)
        }
    };
    Size {
        width: known.width.unwrap_or(width),
        height: known.height.unwrap_or(height),
    }
}
