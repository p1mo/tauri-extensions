# Window controls

Run either example from the crate root with a current stable Rust toolchain.

```sh
cargo run --features native-window --example window_controls
cargo run --manifest-path examples/shared-session/Cargo.toml
```

The first example uses winit and softbuffer. The second runs a Tauri app with both Rust widgets and a WebView. Windows builds of the standalone presenter need Rust 1.92 or newer for glassmere-win32. For Tauri on Windows, install WebView2.

## Example title bars

The Rust example is in [titlebar.rs](../examples/common/titlebar.rs). The HTML version is in [Desk](../examples/shared-session/ui/index.html). Windows and Linux use a custom drag region and three controls. macOS reserves space for the system traffic lights. Mobile layouts keep the title and hide desktop actions.

For a native window opened from JavaScript, pass `customTitlebar: true` to `open_native` when the registered scene draws its own controls. To avoid a second title bar on Windows and Linux, the Rust example sets `.decorations(cfg!(target_os = "macos"))` on its window configuration. Grant window-action only to trusted views. It operates on the invoking window and can minimize or request a close.

## Native elements

```rust
use tauri_extensions::native::{row, text, button, WindowAction};

let title = row().gap(12.)
    .child(text("Drag me").window_drag())
    .child(button("−").window_action(WindowAction::Minimize))
    .child(button("Layouts").snaplayouts())
    .child(button("×").window_action(WindowAction::Close));
```

Each method works on any El. Use separate elements for the two actions. The last action set on an element wins. A drag container leaves nested buttons, inputs, scroll areas and click handlers interactive. Use dedicated title-bar controls for minimize, layout and close. No ID is needed. NativeApp::window_regions() returns visible rectangles after layout and scroll clipping. Headless callers must present those controls themselves.

## WebView elements

Register the tauri-extensions plugin before opening the window. Grant the trusted window tauri-extensions:default or tauri-extensions:allow-window-action. The command operates only on the invoking window.

```html
<header window-drag>
  <span>Drag here</span>
  <button type="button" window-action="minimize">Minimize</button>
  <button type="button" snaplayouts>Layouts</button>
  <button type="button" window-action="close">Close</button>
</header>
```

The script also accepts data-window-drag and data-snaplayouts. Use a button for keyboard access. A positioned element's bounding box comes from getBoundingClientRect(). Click to open the fallback picker. It centers under the control, shifts at horizontal edges and moves above the control when there is insufficient room below. Escape closes it. Use snaplayouts="picker" to force this behavior on Windows too.

## Windows 11

The standalone presenter registers a native maximize hit test automatically. In a Tauri host, follow the shared-session example to enable the same OS flyout for HTML and Rust controls. Add this to the application's Cargo.toml.

```toml
[target.'cfg(windows)'.dependencies]
tauri-plugin-snap-layout = "1.0.9"
```

Register the snap plugin before tauri-extensions.

```rust
let builder = tauri::Builder::default();
#[cfg(windows)]
let builder = builder.plugin(tauri_plugin_snap_layout::init().build());
```

Grant snap-layout:default in a Windows-only capability for the trusted window labels, as in examples/shared-session/capabilities/windows.json. The extension takes over bounds tracking from the plugin's single-ID observer. One native hitbox is active per window. Hover the target to show Windows layouts and click to maximize or restore. The OS chooses timing, placement and available layouts. Enable Snap windows and the maximize-button hover setting in Windows multitasking settings. Without the plugin, Tauri uses the centered in-page picker. The software picker tiles left, maximizes or restores, and tiles right. These manual moves do not create Windows Snap groups.

## Decorations

```rust
let window = tauri_extensions::windows::WindowConfig::new("desk")
    .rounded_corners(true)
    .macos_traffic_lights(true);
```

Use WindowConfig when opening either type of window through a Session. For standalone windows, use the same methods on NativeApp::builder(). On Windows 11 the presenter requests rounded corners through DWM, and Tauri enables the shadow that supports rounded custom frames. Windows decides when to round a window. On macOS, traffic lights enable a decorated overlay title bar. Leave space at the upper left for the system buttons. If using decorations(false), provide a close control.

## Linux and mobile

- Linux uses compositor dragging. The standalone window uses its configuration ID for the Wayland app ID and X11 window class. Wayland can restrict positioning. Tauri uses the monitor work area. Standalone manual tiling uses the entire monitor and may overlap panels.
- On Android and iOS, desktop snapping and dragging are disabled in the WebView script. Add safe-area to a wrapper and use a viewport meta tag with viewport-fit=cover for edge-to-edge iOS content. Insets depend on the host WebView. Android also exposes the CSS variable --ext-visible-height as the visual viewport changes with the keyboard. The document root exposes data-ext-platform.
- The standalone presenter forwards touch events. On Android, call native::run_android(app, activity) from NativeActivity with the AndroidApp handle. The presenter releases the surface on suspend. For standalone iOS, call ios_light_status_bar(true) on the native builder for light status bar text. Mobile still requires the platform app project and SDK.
