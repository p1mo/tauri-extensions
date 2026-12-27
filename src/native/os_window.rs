//! `winit` + `softbuffer` presenter.
//!
//! This is a real window backend, not a stub: it creates a `winit` window,
//! blits [`Frame`](crate::native::Frame) pixels into a `softbuffer` surface,
//! and forwards mouse, wheel, and keyboard events into [`NativeApp`](crate::native::NativeApp).
//!
//! It owns its event loop. Do not call it from inside a Tauri callback; Tauri
//! already runs a platform event loop on the main thread.

use std::num::NonZeroU32;
use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

use super::{Rect, WindowAction};
use crate::error::{Error, Result};
use crate::native::app::NativeApp;
use crate::native::widget::Key as UiKey;

pub(crate) fn run(app: NativeApp) -> Result<()> {
    let event_loop = EventLoop::new().map_err(|err| Error::Native(err.to_string()))?;
    run_loop(app, event_loop)
}

pub(super) fn run_loop(app: NativeApp, event_loop: EventLoop<()>) -> Result<()> {
    let mut host = Host {
        app: Some(app),
        picker: None,
        consumed: false,
        pending: None,
        #[cfg(windows)]
        caption: None,
        window: None,
        surface: None,
        modifiers: ModifiersState::empty(),
    };
    event_loop
        .run_app(&mut host)
        .map_err(|err| Error::Native(err.to_string()))?;
    Ok(())
}

struct Host {
    picker: Option<Rect>,
    consumed: bool,
    pending: Option<(WindowAction, Rect)>,
    #[cfg(windows)]
    caption: Option<glassmere_win32::Caption>,
    app: Option<NativeApp>,
    window: Option<Arc<Window>>,
    modifiers: ModifiersState,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
}

impl ApplicationHandler for Host {
    #[cfg(target_os = "android")]
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.surface = None;
        self.window = None;
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let Some(app) = self.app.as_ref() else {
            return;
        };
        let attrs = Window::default_attributes()
            .with_title(app.title())
            .with_inner_size(LogicalSize::new(app.width() as f64, app.height() as f64))
            .with_resizable(app.resizable())
            .with_decorations(app.decorations());
        #[cfg(windows)]
        let attrs = if app.config().rounded_corners {
            use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
            attrs
                .with_corner_preference(CornerPreference::Round)
                .with_undecorated_shadow(true)
        } else {
            attrs
        };
        #[cfg(target_os = "macos")]
        let attrs = if app.config().traffic_lights {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attrs
                .with_decorations(true)
                .with_fullsize_content_view(true)
                .with_titlebar_transparent(true)
                .with_title_hidden(true)
                .with_titlebar_buttons_hidden(false)
        } else {
            attrs
        };
        #[cfg(target_os = "linux")]
        let attrs = {
            use winit::platform::{
                wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11,
            };
            let attrs = WindowAttributesExtWayland::with_name(
                attrs,
                app.config().id.clone(),
                app.config().id.clone(),
            );
            WindowAttributesExtX11::with_name(
                attrs,
                app.config().id.clone(),
                app.config().id.clone(),
            )
        };
        #[cfg(target_os = "ios")]
        let attrs = {
            use winit::platform::ios::{StatusBarStyle, WindowAttributesExtIOS};
            attrs.with_preferred_status_bar_style(if app.light_status_bar {
                StatusBarStyle::LightContent
            } else {
                StatusBarStyle::Default
            })
        };
        let window = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                eprintln!("native window: {err}");
                event_loop.exit();
                return;
            }
        };
        let context = match softbuffer::Context::new(window.clone()) {
            Ok(context) => context,
            Err(err) => {
                eprintln!("softbuffer context: {err}");
                event_loop.exit();
                return;
            }
        };
        match softbuffer::Surface::new(&context, window.clone()) {
            Ok(surface) => {
                #[cfg(windows)]
                if app.resizable() {
                    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                    if let Ok(handle) = window.window_handle() {
                        if let RawWindowHandle::Win32(win) = handle.as_raw() {
                            self.caption = glassmere_win32::attach(win.hwnd.get());
                        }
                    }
                }
                let size = window.inner_size();
                if let Some(app) = self.app.as_mut() {
                    let _ = app.resize(size.width as f32, size.height as f32);
                }
                window.request_redraw();
                self.surface = Some(surface);
                self.window = Some(window);
            }
            Err(err) => {
                eprintln!("softbuffer surface: {err}");
                event_loop.exit();
            }
        }
    }

    #[cfg(windows)]
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let (Some(caption), Some(window)) = (&self.caption, &self.window) {
            for event in caption.take_input() {
                use glassmere_win32::CaptionInput;
                if let Some(app) = self.app.as_mut() {
                    match event {
                        CaptionInput::Hover(x, y) => {
                            let _ = app.pointer_move(x as f32, y as f32);
                        }
                        CaptionInput::Left => {
                            let _ = app.pointer_move(-1., -1.);
                        }
                        CaptionInput::Up(_, _) => window.set_maximized(!window.is_maximized()),
                        _ => continue,
                    }
                    window.request_redraw();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(app) = self.app.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                app.close();
                event_loop.exit();
            }
            WindowEvent::CursorLeft { .. } => {
                let _ = app.pointer_move(-1., -1.);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Focused(false) => {
                self.pending = None;
                self.consumed = false;
                let _ = app.pointer_up(-1., -1.);
                self.picker = None;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Resized(size) => {
                self.picker = None;
                let _ = app.resize(size.width as f32, size.height as f32);
                if let (Some(surface), Some(w), Some(h)) = (
                    self.surface.as_mut(),
                    NonZeroU32::new(size.width.max(1)),
                    NonZeroU32::new(size.height.max(1)),
                ) {
                    let _ = surface.resize(w, h);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                #[cfg(windows)]
                if let Some(caption) = &self.caption {
                    let regions = app.window_regions().unwrap_or_default();
                    let pos = app.pointer();
                    let mut targets = regions
                        .iter()
                        .filter(|(action, _)| *action == WindowAction::Snap);
                    let active = targets
                        .clone()
                        .find(|(_, r)| r.contains(pos.0, pos.1))
                        .or_else(|| targets.next());
                    caption.set_maximize(active.map(|(_, r)| {
                        (
                            r.x.round() as i32,
                            r.y.round() as i32,
                            (r.x + r.width).round() as i32,
                            (r.y + r.height).round() as i32,
                        )
                    }));
                }
                if let Err(err) = present(app, self.surface.as_mut(), self.picker) {
                    eprintln!("present: {err}");
                }
                if app.close_requested() {
                    event_loop.exit();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let _ = app.pointer_move(position.x as f32, position.y as f32);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Touch(touch) => {
                use winit::event::TouchPhase;
                let (x, y) = (touch.location.x as f32, touch.location.y as f32);
                match touch.phase {
                    TouchPhase::Started => {
                        let _ = app.pointer_down(x, y);
                    }
                    TouchPhase::Moved => {
                        let _ = app.pointer_move(x, y);
                    }
                    TouchPhase::Ended => {
                        let _ = app.pointer_up(x, y);
                    }
                    TouchPhase::Cancelled => {
                        let _ = app.pointer_up(-1., -1.);
                    }
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let pos = app.pointer();
                if state == ElementState::Pressed {
                    self.consumed = false;
                    if let Some(window) = &self.window {
                        if let Some(rect) = self.picker.take() {
                            if rect.contains(pos.0, pos.1) {
                                tile(window, ((pos.0 - rect.x) * 3. / rect.width) as usize);
                            }
                            self.consumed = true;
                        } else if let Some((action, rect)) = app
                            .window_regions()
                            .unwrap_or_default()
                            .into_iter()
                            .find(|(_, r)| r.contains(pos.0, pos.1))
                        {
                            match action {
                                WindowAction::Minimize | WindowAction::Close => {
                                    self.pending = Some((action, rect));
                                    let _ = app.pointer_down(pos.0, pos.1);
                                }
                                WindowAction::Drag => {
                                    let _ = window.drag_window();
                                }
                                WindowAction::Snap if app.resizable() => {
                                    self.picker = Some(picker_bounds(
                                        rect,
                                        app.width(),
                                        app.height(),
                                        window.scale_factor() as f32,
                                    ));
                                }
                                _ => {}
                            }
                            self.consumed = true;
                        }
                    }
                    if !self.consumed {
                        let _ = app.pointer_down(pos.0, pos.1);
                    }
                } else {
                    if let Some((action, rect)) = self.pending.take() {
                        let _ = app.pointer_up(-1., -1.);
                        let _ = app.pointer_move(pos.0, pos.1);
                        if rect.contains(pos.0, pos.1) {
                            if action == WindowAction::Close {
                                app.close();
                                event_loop.exit();
                            } else if let Some(window) = &self.window {
                                window.set_minimized(true);
                            }
                        }
                    } else if !self.consumed {
                        let _ = app.pointer_up(pos.0, pos.1);
                    }
                    self.consumed = false;
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 36.0,
                    MouseScrollDelta::PixelDelta(pos) => -pos.y as f32,
                };
                let pos = last_pointer(app);
                let _ = app.scroll_at(pos.0, pos.1, dy);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                // Shortcuts are not text. Ctrl+Alt stays, because that is AltGr.
                let mods = self.modifiers;
                if mods.super_key() || (mods.control_key() && !mods.alt_key()) {
                    return;
                }
                if let Some(key) = map_key(&event.logical_key) {
                    if key == UiKey::Escape && self.picker.is_some() {
                        self.picker = None;
                    } else {
                        let _ = app.key(key);
                    }
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            _ => {}
        }
    }
}

fn last_pointer(app: &NativeApp) -> (f32, f32) {
    app.pointer()
}

fn map_key(key: &Key) -> Option<UiKey> {
    match key {
        Key::Named(NamedKey::Enter) => Some(UiKey::Enter),
        Key::Named(NamedKey::Space) => Some(UiKey::Char(' ')),
        Key::Named(NamedKey::Backspace) => Some(UiKey::Backspace),
        Key::Named(NamedKey::Tab) => Some(UiKey::Tab),
        Key::Named(NamedKey::Escape) => Some(UiKey::Escape),
        Key::Named(NamedKey::ArrowUp) => Some(UiKey::Up),
        Key::Named(NamedKey::ArrowDown) => Some(UiKey::Down),
        Key::Named(NamedKey::ArrowLeft) => Some(UiKey::Left),
        Key::Named(NamedKey::ArrowRight) => Some(UiKey::Right),
        Key::Character(text) => text.chars().next().map(UiKey::Char),
        _ => None,
    }
}

fn present(
    app: &mut NativeApp,
    surface: Option<&mut softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    picker: Option<Rect>,
) -> Result<()> {
    let Some(surface) = surface else {
        return Ok(());
    };
    let frame = app.render()?;
    let width =
        NonZeroU32::new(frame.width.max(1)).ok_or_else(|| Error::Native("zero width".into()))?;
    let height =
        NonZeroU32::new(frame.height.max(1)).ok_or_else(|| Error::Native("zero height".into()))?;
    surface
        .resize(width, height)
        .map_err(|err| Error::Native(err.to_string()))?;
    let mut buffer = surface
        .buffer_mut()
        .map_err(|err| Error::Native(err.to_string()))?;
    for (index, pixel) in frame.pixels.as_chunks::<4>().0.iter().enumerate() {
        if index >= buffer.len() {
            break;
        }
        buffer[index] = pixel[2] as u32 | ((pixel[1] as u32) << 8) | ((pixel[0] as u32) << 16);
    }
    if let Some(r) = picker {
        // Three miniature window previews. Highlight the selected half of each.
        let stride = frame.width as usize;
        for y in r.y as usize..((r.y + r.height) as usize).min(frame.height as usize) {
            for x in r.x as usize..((r.x + r.width) as usize).min(stride) {
                let u = (x as f32 - r.x) * 3. / r.width;
                let v = (y as f32 - r.y) / r.height;
                let inside = (0.09..0.91).contains(&u.fract()) && (0.18..0.82).contains(&v);
                let lit = match u as usize {
                    0 => u.fract() < 0.5,
                    1 => true,
                    _ => u.fract() >= 0.5,
                };
                buffer[y * stride + x] = if !inside {
                    0x202733
                } else if lit {
                    0x80ceff
                } else {
                    0x465569
                };
            }
        }
    }
    buffer
        .present()
        .map_err(|err| Error::Native(err.to_string()))?;
    Ok(())
}

fn picker_bounds(anchor: Rect, w: f32, h: f32, scale: f32) -> Rect {
    let width = (168. * scale).min(w);
    let height = (52. * scale).min(h);
    let x = (anchor.x + (anchor.width - width) / 2.).clamp(0., w - width);
    let below = anchor.y + anchor.height + 6. * scale;
    let y = if below + height <= h {
        below
    } else {
        (anchor.y - height - 6. * scale).max(0.)
    };
    Rect::new(x, y, width, height)
}

fn tile(window: &Window, index: usize) {
    if index == 1 {
        window.set_maximized(!window.is_maximized());
        return;
    }
    let Some(monitor) = window.current_monitor() else {
        return;
    };
    let size = monitor.size();
    let mut origin = monitor.position();
    let split = size.width / 2;
    let width = if index == 0 {
        split
    } else {
        origin.x += split as i32;
        size.width - split
    };
    window.set_maximized(false);
    let outer = window.outer_size();
    let inner = window.inner_size();
    let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(
        width
            .saturating_sub(outer.width.saturating_sub(inner.width))
            .max(1),
        size.height
            .saturating_sub(outer.height.saturating_sub(inner.height))
            .max(1),
    ));
    window.set_outer_position(origin);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn space_bar_types_a_space() {
        assert_eq!(
            map_key(&Key::Named(NamedKey::Space)),
            Some(UiKey::Char(' '))
        );
    }

    #[test]
    fn picker_centers_and_stays_visible() {
        let r = picker_bounds(Rect::new(390., 30., 60., 20.), 800., 600., 1.5);
        assert_eq!(r.x + r.width / 2., 420.);
        assert_eq!(r.y, 59.);
        let r = picker_bounds(Rect::new(0., 90., 10., 10.), 120., 100., 1.);
        assert_eq!((r.x, r.width), (0., 120.));
        assert!(r.y + r.height <= 90.);
    }
}
