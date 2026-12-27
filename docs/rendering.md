# Rendering

Taffy does not draw. `native::render` walks the laid-out tree and fills a `tiny_skia::Pixmap`.

## Pipeline

1. `Interface::layout` runs Taffy for the current window size.
2. The renderer clears to the app background.
3. Each node is painted in tree order: rounded rectangle fill, border stroke, image blit, text.
4. Scroll nodes install a clip rectangle. Children outside it are not painted and not hit-tested.
5. The pixmap is unpremultiplied into a straight RGBA `Frame`.
6. `Frame::save_png` writes a PNG with the `png` crate. `native::run` blits the same bytes into a `softbuffer` surface as 0RGB.

Button fill changes with state: hover lightens the background, press darkens it. The label stays the button's text color.

## Text

Glyphs are rasterized by fontdue from Liberation Sans (Regular), which ships in `assets/`. Coverage bitmaps are cached by `(char, size in half-points)`. They are blitted into the pixmap as opaque coverage against the text color. Destinations that are already transparent stay consistent with tiny-skia's premultiplied buffer because the blit writes premultiplied pixels.

The font is SIL Open Font License. The copyright notice is `assets/LICENSE-LIBERATION.txt`.

## Why tiny-skia and softbuffer

- tiny-skia is pure Rust, so `native-ui` builds without a GPU, a display, or system headers. Tests can assert pixels.
- softbuffer presents those pixels on a winit window without picking a GPU API. wgpu would be a second backend, not a requirement for a correct UI, and it needs more platform setup than this crate's optional window path can justify.
- The renderer is a separate module from the widget tree and from the window loop. A future backend can consume `Frame` or the same display list.

## What you can assert

`Frame::pixel(x, y)` returns `[r, g, b, a]`. Tests check that a click changes a button pixel and that a miss does not. The example PNGs are the same `Frame` type.

## Clipping limits

Rounded corners are drawn. A scroll clip is a hard rectangle, so a rounded child can be cut flat at the scroll edge. There is no filter, shadow, or layer opacity besides the color alpha.
