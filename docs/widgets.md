# Widgets

Builders live in `tauri_extensions::native` and return `El`.

| Function | Role |
| --- | --- |
| `column` | Vertical flex |
| `row` | Horizontal flex |
| `grid` | Grid. Set `columns` and `rows` |
| `block` | Column flex, for callers who want explicit child sizes |
| `flow` | Block layout |
| `panel` | Column with padding, gap, radius, and a surface color |
| `text` | Leaf. The string is measured |
| `button` | Padded, rounded, focusable. The label is a child, so clicks on the label hit the button |
| `scroll` | Clip and scroll container |
| `text_input` | Single-line field. Placeholder when empty |
| `image_rgba` | Straight RGBA8 leaf with an intrinsic pixel size |

## Style methods

`id`, `padding`, `padding_xy`, `margin`, `gap`, `background`, `color`, `radius`, `border`, `width`, `height`, `min_width`, `min_height`, `max_width`, `max_height`, `grow`, `font_size`, `align`, `justify`, `columns`, `rows`, `child`, `children`, `on_click`, `on_drag`.

`id` is how `rect_of`, `set_text`, and `text_of` find a node. Duplicate ids are a programmer error; the first one wins on lookup.

## Color

`Color::rgb`, `Color::rgba`, and `Color::hex`. Hex accepts `#RGB`, `#RRGGBB`, and `#RRGGBBAA`. `mix`, `lighten`, and `darken` are used by the button hover and press states.

## Images

```rust
image_rgba(2, 2, vec![
    255, 0, 0, 255,  0, 255, 0, 255,
    0, 0, 255, 255,  255, 255, 255, 255,
])
```

The buffer length should be `width * height * 4`. A short buffer paints nothing for the missing pixels rather than panicking.

## Extending

Prefer a function that composes the built-in nodes. If you need a new paint path, `LayoutKind` is crate-private on purpose: new painting belongs in `render` next to the existing kinds, with a hit-test rule in `tree`. That keeps third-party code from depending on Taffy node ids.
