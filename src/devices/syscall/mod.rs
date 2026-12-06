use std::sync::{Mutex, PoisonError};

use enigo::{Axis, Direction, Enigo, Keyboard, Mouse};
use errors::{SysCallConnectionError, SysCallSendError};

use crate::{
    button_state::{ButtonState, MwheelState},
    errors::InputMiddlewareSendError,
    keyboardkeys::KeyboardKey,
    InputMiddlewareDeviceAction,
};

pub mod errors;
mod keyboard;

/// Re-exported so [`SysCallConfig::settings`] can be built without depending on enigo directly.
pub use enigo::Settings;

#[derive(Debug, Clone)]
pub struct SysCallConfig {
    pub settings: Settings,
}

impl Default for SysCallConfig {
    /// enigo's defaults, except `linux_delay` is 0: on X11 that delay is applied by the
    /// server to every button event, and it only matters when typing text.
    fn default() -> Self {
        Self {
            settings: Settings {
                linux_delay: 0,
                ..Settings::default()
            },
        }
    }
}

impl SysCallConfig {
    pub fn new(settings: Settings) -> Self {
        Self { settings }
    }
}

/// Simulates input through the OS (X11 on Linux/BSD, SendInput on Windows, CGEvent on macOS).
///
/// With the `syscall_wayland` feature, a Wayland session is driven through the compositor's
/// virtual keyboard/pointer protocols instead (wlroots, Hyprland, ...), falling back to X11.
///
/// Keys and buttons still held when this is dropped are released.
pub struct SysCall {
    // `Enigo` isn't `Sync` on every platform. Every method takes `&mut self`, so the
    // mutex is only ever accessed through `get_mut` and never actually locked.
    enigo: Mutex<Enigo>,
}

impl SysCall {
    pub fn new(config: SysCallConfig) -> Result<SysCall, SysCallConnectionError> {
        let enigo = connect(&config.settings)
            .map_err(|e| SysCallConnectionError(std::io::Error::other(e)))?;
        Ok(Self {
            enigo: Mutex::new(enigo),
        })
    }

    fn enigo(&mut self) -> &mut Enigo {
        self.enigo.get_mut().unwrap_or_else(PoisonError::into_inner)
    }

    fn button(
        &mut self,
        button: enigo::Button,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.enigo()
            .button(button, direction(state))
            .map_err(SysCallSendError)?;
        Ok(())
    }

    fn key(&mut self, key: KeyboardKey, dir: Direction) -> Result<(), InputMiddlewareSendError> {
        let enigo_key = key.as_enigo_key().ok_or_else(|| {
            InputMiddlewareSendError(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                format!("{key:?} can't be simulated on this platform"),
            ))
        })?;
        self.enigo().key(enigo_key, dir).map_err(SysCallSendError)?;
        Ok(())
    }
}

/// Open an enigo connection through exactly one backend.
///
/// enigo sends every event through every backend that connected, so with both X11 and
/// Wayland compiled in, XWayland clients would receive each event twice. Each attempt
/// therefore disables the other backend: an empty X11 display name is rejected by x11rb's
/// parser, and a Wayland display name with no socket behind it fails to connect.
#[cfg(all(feature = "syscall_wayland", unix, not(target_os = "macos")))]
fn connect(settings: &Settings) -> Result<Enigo, enigo::NewConError> {
    const NO_WAYLAND: &str = "input-middleware-wayland-disabled";

    let wayland_session =
        settings.wayland_display.is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
    if wayland_session {
        let wayland_only = Settings {
            x11_display: Some(String::new()),
            ..settings.clone()
        };
        match Enigo::new(&wayland_only) {
            Ok(enigo) => {
                log::debug!("simulating input via Wayland");
                return Ok(enigo);
            }
            Err(e) => log::warn!("Wayland input unavailable ({e}), falling back to X11"),
        }
    }
    let x11_only = Settings {
        wayland_display: Some(NO_WAYLAND.into()),
        ..settings.clone()
    };
    Enigo::new(&x11_only)
}

#[cfg(not(all(feature = "syscall_wayland", unix, not(target_os = "macos"))))]
fn connect(settings: &Settings) -> Result<Enigo, enigo::NewConError> {
    Enigo::new(settings)
}

fn direction(state: ButtonState) -> Direction {
    match state {
        ButtonState::Pressed => Direction::Press,
        ButtonState::Released => Direction::Release,
    }
}
impl InputMiddlewareDeviceAction for SysCall {
    fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        self.key(key, Direction::Press)
    }

    fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        self.key(key, Direction::Release)
    }

    fn mouse_left_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        self.button(enigo::Button::Left, state)
    }

    fn mouse_right_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        self.button(enigo::Button::Right, state)
    }

    fn mouse_middle_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        self.button(enigo::Button::Middle, state)
    }

    fn mouse_side1_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        self.button(enigo::Button::Back, state)
    }

    fn mouse_side2_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        self.button(enigo::Button::Forward, state)
    }

    fn mouse_wheel_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        self.button(enigo::Button::Middle, state)
    }

    fn mouse_wheel(&mut self, state: MwheelState) -> Result<(), InputMiddlewareSendError> {
        // Positive is up for MwheelState, but enigo scrolls down for positive values.
        let amount: i32 = state.into();
        if amount != 0 {
            self.enigo()
                .scroll(-amount, Axis::Vertical)
                .map_err(SysCallSendError)?;
        }
        Ok(())
    }

    fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError> {
        self.enigo()
            .move_mouse(pos[0], pos[1], enigo::Coordinate::Rel)
            .map_err(SysCallSendError)?;
        Ok(())
    }
}
