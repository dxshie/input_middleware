//! Non-blocking devices for tokio (feature `tokio`).
//!
//! Devices that talk over the network have native async implementations:
//! QMP ([`AsyncQMPConnection`]) and KMBox Net ([`AsyncKMBoxNet`]). They never block a
//! runtime thread, and every wait is bounded by the device's configured timeout.
//!
//! Devices built on blocking OS or USB APIs (SysCall via enigo, KMBox A via hidapi) have
//! no async version. [`AsyncInputMiddleware::new`] returns
//! [`AsyncInputMiddlewareConnectionError::Unsupported`] for them, handing the config back
//! so it can be opened with [`InputMiddleware::new`](crate::InputMiddleware::new) and
//! driven from a dedicated thread:
//!
//! ```no_run
//! # async fn run(device: input_middleware::InputDevice) {
//! use input_middleware::async_device::{
//!     AsyncInputMiddleware, AsyncInputMiddlewareConnectionError,
//!     AsyncInputMiddlewareDeviceAction,
//! };
//! use input_middleware::InputMiddleware;
//!
//! match AsyncInputMiddleware::new(device).await {
//!     Ok(mut device) => device.mouse_move([5, 0]).await.unwrap(),
//!     Err(AsyncInputMiddlewareConnectionError::Unsupported(device)) => {
//!         // Blocking device: give it its own thread.
//!         std::thread::spawn(move || {
//!             let mut device = InputMiddleware::new(device).unwrap();
//!             device.mouse_move([5, 0]).unwrap();
//!         });
//!     }
//!     Err(e) => eprintln!("connection failed: {e}"),
//! }
//! # }
//! ```

use std::future::Future;

use thiserror::Error;

#[cfg(feature = "kmbox_net")]
pub use crate::devices::kmbox_net::AsyncKMBoxNet;
#[cfg(feature = "qmp")]
pub use crate::devices::qmp::AsyncQMPConnection;
use crate::{
    button_state::{ButtonState, MwheelState},
    errors::InputMiddlewareSendError,
    keyboardkeys::KeyboardKey,
    InputDevice,
};

/// The async counterpart of [`InputMiddlewareDeviceAction`](crate::InputMiddlewareDeviceAction).
///
/// All returned futures are `Send`, so they can be awaited inside `tokio::spawn`.
pub trait AsyncInputMiddlewareDeviceAction: Send {
    /// Press a key
    fn keyboard_keydown(
        &mut self,
        key: KeyboardKey,
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
    /// Release a key
    fn keyboard_keyup(
        &mut self,
        key: KeyboardKey,
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
    /// click the mouse left
    fn mouse_left_click(
        &mut self,
        state: ButtonState,
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
    /// click the mouse right
    fn mouse_right_click(
        &mut self,
        state: ButtonState,
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
    /// click the mouse middle
    fn mouse_middle_click(
        &mut self,
        state: ButtonState,
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
    /// click the mouse side1
    fn mouse_side1_click(
        &mut self,
        state: ButtonState,
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
    /// click the mouse side2
    fn mouse_side2_click(
        &mut self,
        state: ButtonState,
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
    /// click the mouse wheel
    fn mouse_wheel_click(
        &mut self,
        state: ButtonState,
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
    /// Move the mouse wheel.
    fn mouse_wheel(
        &mut self,
        state: MwheelState,
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
    /// Move the mouse to the given position relative.
    fn mouse_move(
        &mut self,
        pos: [i32; 2],
    ) -> impl Future<Output = Result<(), InputMiddlewareSendError>> + Send;
}

#[derive(Error, Debug)]
pub enum AsyncInputMiddlewareConnectionError {
    /// The device has no async implementation. The config is returned so the device can
    /// be opened with [`InputMiddleware::new`](crate::InputMiddleware::new) on its own thread.
    #[error(
        "{} has no async support; open it with InputMiddleware::new and drive it from a dedicated thread",
        .0.name()
    )]
    Unsupported(InputDevice),
    #[error(transparent)]
    Connection(#[from] std::io::Error),
}

/// Opens devices that support async I/O.
pub struct AsyncInputMiddleware;

impl AsyncInputMiddleware {
    pub async fn new(
        device: InputDevice,
    ) -> Result<AsyncInputDevice, AsyncInputMiddlewareConnectionError> {
        match device {
            #[cfg(feature = "qmp")]
            InputDevice::QMP(config) => Ok(AsyncInputDevice::QMP(
                AsyncQMPConnection::new(config).await.map_err(|e| e.0)?,
            )),
            #[cfg(feature = "kmbox_net")]
            InputDevice::KMBoxNet(config) => Ok(AsyncInputDevice::KMBoxNet(
                AsyncKMBoxNet::new(config).await.map_err(|e| e.0)?,
            )),
            #[allow(unreachable_patterns)]
            other => Err(AsyncInputMiddlewareConnectionError::Unsupported(other)),
        }
    }
}

/// An opened async device. Use it through [`AsyncInputMiddlewareDeviceAction`], or match
/// on it to reach device-specific methods.
#[derive(Debug)]
#[non_exhaustive]
pub enum AsyncInputDevice {
    #[cfg(feature = "qmp")]
    QMP(AsyncQMPConnection),
    #[cfg(feature = "kmbox_net")]
    KMBoxNet(AsyncKMBoxNet),
}

macro_rules! dispatch {
    ($self:ident, $method:ident($($arg:expr),*)) => {
        match $self {
            #[cfg(feature = "qmp")]
            AsyncInputDevice::QMP(d) => d.$method($($arg),*).await,
            #[cfg(feature = "kmbox_net")]
            AsyncInputDevice::KMBoxNet(d) => d.$method($($arg),*).await,
        }
    };
}

impl AsyncInputMiddlewareDeviceAction for AsyncInputDevice {
    async fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, keyboard_keydown(key))
    }

    async fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, keyboard_keyup(key))
    }

    async fn mouse_left_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, mouse_left_click(state))
    }

    async fn mouse_right_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, mouse_right_click(state))
    }

    async fn mouse_middle_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, mouse_middle_click(state))
    }

    async fn mouse_side1_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, mouse_side1_click(state))
    }

    async fn mouse_side2_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, mouse_side2_click(state))
    }

    async fn mouse_wheel_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, mouse_wheel_click(state))
    }

    async fn mouse_wheel(&mut self, state: MwheelState) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, mouse_wheel(state))
    }

    async fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError> {
        dispatch!(self, mouse_move(pos))
    }
}
