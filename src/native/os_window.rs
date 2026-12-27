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
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::error::{Error, Result};
use crate::native::app::NativeApp;
use crate::native::widget::Key as UiKey;

pub(crate) fn run(app: NativeApp) -> Result<()> {
    let event_loop = EventLoop::new().map_err(|err| Error::Native(err.to_string()))?;
    let mut host = Host {
        app: Some(app),
        window: None,
        surface: None,
    };
    event_loop
        .run_app(&mut host)
        .map_err(|err| Error::Native(err.to_string()))?;
    Ok(())
}

struct Host {
    app: Option<NativeApp>,
    window: Option<Arc<Window>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
}

impl ApplicationHandler for Host {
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
                self.surface = Some(surface);
                self.window = Some(window);
            }
            Err(err) => {
                eprintln!("softbuffer surface: {err}");
                event_loop.exit();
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
            WindowEvent::Resized(size) => {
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
                if let Err(err) = present(app, self.surface.as_mut()) {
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
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let pos = app.pointer();
                if state == ElementState::Pressed {
                    let _ = app.pointer_down(pos.0, pos.1);
                } else {
                    let _ = app.pointer_up(pos.0, pos.1);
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
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                if let Some(key) = map_key(&event.logical_key) {
                    let _ = app.key(key);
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
    for (index, pixel) in frame.pixels.chunks_exact(4).enumerate() {
        if index >= buffer.len() {
            break;
        }
        buffer[index] = pixel[2] as u32 | ((pixel[1] as u32) << 8) | ((pixel[0] as u32) << 16);
    }
    buffer
        .present()
        .map_err(|err| Error::Native(err.to_string()))?;
    Ok(())
}
