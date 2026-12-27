# Layout

Layout is [Taffy](https://docs.rs/taffy) 0.17 (`TaffyTree`) with flexbox, grid, and block layout enabled. The public style types are `Dim`, `Align`, `Justify`, `Track`, and `Edges`. You do not hold `taffy::NodeId` in application code.

## Flex

`column()` and `row()` are flex containers. `block()` is also a column, so an explicit width and height on a child are definite flex sizes. Use `flow()` when you want CSS block layout instead.

```rust
use tauri_extensions::native::{column, px, row, text};

column()
    .padding(24.0)
    .gap(12.0)
    .child(text("Title").font_size(28.0))
    .child(row().gap(8.0).child(text("Left")).child(text("Right").grow(1.0)));
```

`padding`, `margin`, and `gap` accept a single length in pixels. `padding_xy` sets vertical and horizontal padding. Percentage and point sizes go through `Dim`:

```rust
use tauri_extensions::native::{fraction, px};

widget.width(px(180.0)).height(fraction(1.0));
```

`fraction(1.0)` is 100% of the parent. Taffy's `percent(1.0)` is 100%, not 1%. The wrapper hides that.

## Grid

```rust
use tauri_extensions::native::{grid, Track};

grid()
    .columns([Track::fr(1.0), Track::fr(1.0), Track::px(180.0)])
    .rows([Track::px(72.0)])
    .gap(12.0)
    .child(cell_a)
    .child(cell_b)
    .child(cell_c);
```

`Track::auto` maps to min-content. Grid children are placed in order.

## Text measurement

A text leaf measures itself with the font engine:

- Max-content: one line, the width of the string.
- Min-content: the widest word.
- A definite width: wrap on word boundaries.

Newlines are hard breaks. The line height comes from the font's metrics at the requested size. There is no HarfBuzz shaping. See [limitations](limitations.md).

## Known dimensions

If Taffy already knows both the width and the height of a leaf, measure returns those values. It does not measure text and then throw the style away. A leaf with no text and no image, and with an indefinite axis, reports 0 on that axis.

## Resize

`NativeApp::resize` updates the root available space and recomputes layout. Flex children using `fraction` or `grow` move. The root defaults to 100% of the window when you do not set a size on the top `El`.

## Scroll

`scroll()` clips hit testing and painting to its padding box. A positive `scroll_at` delta increases the scroll offset, which moves children up. The offset is not allowed to go negative, and it stops when the content is fully visible.
