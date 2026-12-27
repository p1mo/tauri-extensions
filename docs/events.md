# Input and events

`NativeApp` is the headless event API. `native::run` translates winit events into the same calls.

| Call | Effect |
| --- | --- |
| `pointer_move(x, y)` | Updates hover. The topmost node under the point wins |
| `pointer_down` / `pointer_up` | Press and release. A release on the same target as the press is a click |
| `click_at(x, y)` | Move, down, up |
| `scroll_at(x, y, dy)` | Scrolls the nearest scroll ancestor. Positive `dy` increases the offset and moves content up |
| `key(key)` | Focus and text input |
| `resize(w, h)` | Relayout |
| `close` | Sets `close_requested` |

## Hit testing

Hits walk the tree front to back using layout rectangles intersected with scroll clips. A point on padding counts. A point in the margin does not. A point outside a scroll clip misses even if a child rectangle would otherwise contain it.

Clicks bubble to the nearest ancestor with `on_click`. That is why a button's label, which is a child text node, still activates the button.

## Drag

`pointer_down` captures the hit node. While the button is held, moves call that node's `on_drag` with the delta since the previous event, even if the pointer has left the node. Release clears the capture. The handler does not reorder children for you.

## Keyboard

`Key` is `Char`, `Enter`, `Backspace`, `Tab`, `Escape`, and the four arrows.

- `Tab` moves focus through focusable nodes (buttons and text inputs), wrapping at the ends.
- `Enter` and `Space` activate the focused button.
- Characters and `Backspace` edit the focused text input. Other nodes ignore them.
- `Escape` clears focus.

There is no IME, no selection, and no clipboard. A text input is a single line; newlines are not inserted.

## Hover and press

Hover is the node under the pointer. Press is the node that received `pointer_down` until release. Both affect button paint. They are recomputed after layout changes, so a resize that moves a button out from under the cursor drops the hover.

## OS window mapping

In `native-window`:

- Cursor movement calls `pointer_move`.
- Left button calls `pointer_down` / `pointer_up` at the last pointer position.
- Wheel lines are scaled by 36 pixels. Pixel deltas are used as-is. Both are negated before `scroll_at`, so a positive winit delta decreases the scroll offset.
- Named keys map to `Key`. A character key uses the first char of winit's text.
- Close requests `app.close()` and exits the loop.
- Resize updates the surface and the layout, then redraws.

Failures from the surface are printed and do not panic. The loop is still a separate winit loop and cannot open a WebView. See [architecture](architecture.md).

## Shared with WebViews

When the tree is attached to a [`Session`](plugin.md):

| Name | When |
| --- | --- |
| `window-opened` | Either side opens a window. Payload has `window`, `mode`, and `title` |
| `window-closed` | A widget calls `close`, or the OS close button fires. The OS path does not ask the host to close the window a second time |
| `click` | A native widget activates. Payload has `widget` |
| anything you `emit` | Native `Ui::emit` or the WebView `emit` command. Both sides observe it |

The shell page forwards hover, press, scroll, and keys. A resize of the Tauri window relayouts the native tree and the page paints the new PNG. `native::run` does not publish onto this stream; it has no session.
