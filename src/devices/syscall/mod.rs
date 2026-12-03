use enigo::{Axis, Direction, Keyboard, Mouse, Settings};
use errors::{SysCallConnectionError, SysCallSendError};

use crate::{
    button_state::{ButtonState, MwheelState},
    errors::InputMiddlewareSendError,
    keyboardkeys::KeyboardKey,
    InputMiddlewareDeviceAction,
};

pub mod errors;
mod keyboard;

#[derive(Debug, Clone)]
pub struct SysCallConfig;

pub struct SysCall(enigo::Enigo);

unsafe impl Send for SysCall {}
unsafe impl Sync for SysCall {}

impl SysCall {
    /// Connect to the OS input system (X11 on Linux, SendInput on Windows).
    pub fn new(_config: SysCallConfig) -> Result<SysCall, SysCallConnectionError> {
        let enigo = enigo::Enigo::new(&Settings::default())
            .map_err(|e| SysCallConnectionError(std::io::Error::other(e)))?;
        Ok(Self(enigo))
    }

    fn button(
        &mut self,
        button: enigo::Button,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.0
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
        self.0.key(enigo_key, dir).map_err(SysCallSendError)?;
        Ok(())
    }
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
            self.0
                .scroll(-amount, Axis::Vertical)
                .map_err(SysCallSendError)?;
        }
        Ok(())
    }

    fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError> {
        self.0
            .move_mouse(pos[0], pos[1], enigo::Coordinate::Rel)
            .map_err(SysCallSendError)?;
        Ok(())
    }
}
