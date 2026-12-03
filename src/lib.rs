//! # Input Middleware
//!
//! ## Synopsis
//!
//! Input Middleware is a crate that implements various input methods that act as a middleman between input devices and the computer.
//! Each method may have it's own way of connecting and communicating which is abstracted away in this crate.
//!
//! # Supported Devices
//!
//! - ✅ Enigo (SysCall) [windows, linux]
//! - ✅ QMP Qemu (TCP Stream)
//! - ✅ KMBox_Net (UDP)
//! - ✅ KMBox_A (USB HID)
//! - ❌ KMBox_B (COM)
//! - ... open a issue if you want more support or create a PR
//!
//! # Example
//! ```no_run
//! use input_middleware::devices::kmbox_net::{KMBoxNet, KMBoxNetConfig};
//!
//! // The IP, port and UUID are shown on the box's display.
//! let config = KMBoxNetConfig::new("192.168.2.188", 16824, "4E5C5A9B");
//! match KMBoxNet::new(config) {
//!     Ok(mut km) => {
//!         km.mouse_move([1, 1]).unwrap();
//!         // ...
//!     }
//!     Err(e) => println!("Failed to connect to KMBox Net: {e}"),
//! }
//! ```

use button_state::{ButtonState, MwheelState};
#[cfg(feature = "kmbox_a")]
use devices::kmbox_a::{KMBoxA, KMBoxAConfig};
#[cfg(feature = "kmbox_net")]
use devices::kmbox_net::{KMBoxNet, KMBoxNetConfig};
#[cfg(feature = "qmp")]
use devices::qmp::{QMPConfig, QMPConnection};
#[cfg(feature = "syscall")]
use devices::syscall::{SysCall, SysCallConfig};
use errors::{InputMiddlewareConnectionError, InputMiddlewareSendError};
use keyboardkeys::KeyboardKey;

#[cfg(all(feature = "tokio", any(feature = "qmp", feature = "kmbox_net")))]
pub mod async_device;
pub mod button_state;
pub mod devices;
pub mod errors;
#[cfg(any(feature = "kmbox_net", feature = "kmbox_a"))]
mod hid;
pub mod keyboardkeys;

#[derive(Debug, Clone)]
pub enum InputDevice {
    #[cfg(feature = "kmbox_net")]
    KMBoxNet(KMBoxNetConfig),
    #[cfg(feature = "kmbox_a")]
    KMBoxA(KMBoxAConfig),
    #[cfg(feature = "syscall")]
    SysCall(SysCallConfig),
    #[cfg(feature = "qmp")]
    QMP(QMPConfig),
}

impl InputDevice {
    /// Human-readable device name, e.g. for error messages.
    pub fn name(&self) -> &'static str {
        match self {
            #[cfg(feature = "kmbox_net")]
            Self::KMBoxNet(_) => "KMBox Net",
            #[cfg(feature = "kmbox_a")]
            Self::KMBoxA(_) => "KMBox A",
            #[cfg(feature = "syscall")]
            Self::SysCall(_) => "SysCall (enigo)",
            #[cfg(feature = "qmp")]
            Self::QMP(_) => "QMP",
        }
    }
}

/// InputMiddleware is the main struct that is used to create a new input device.
pub struct InputMiddleware;

impl InputMiddleware {
    pub fn new(
        device: InputDevice,
    ) -> Result<Box<dyn InputMiddlewareDeviceAction>, InputMiddlewareConnectionError> {
        match device {
            #[cfg(feature = "kmbox_net")]
            InputDevice::KMBoxNet(config) => {
                let km = KMBoxNet::new(config.clone())
                    .map_err(|e| InputMiddlewareConnectionError(e.0))?;
                Ok(Box::new(km))
            }
            #[cfg(feature = "kmbox_a")]
            InputDevice::KMBoxA(config) => {
                let km = KMBoxA::new(config).map_err(|e| InputMiddlewareConnectionError(e.0))?;
                Ok(Box::new(km))
            }
            #[cfg(feature = "syscall")]
            InputDevice::SysCall(config) => {
                let syscall = SysCall::new(config.clone())
                    .map_err(|e| InputMiddlewareConnectionError(e.0))?;
                Ok(Box::new(syscall))
            }
            #[cfg(feature = "qmp")]
            InputDevice::QMP(config) => {
                let qmp = QMPConnection::new(config.clone())
                    .map_err(|e| InputMiddlewareConnectionError(e.0))?;
                Ok(Box::new(qmp))
            }
        }
    }
}

/// The InputMiddlewareDeviceAction trait is used to define the actions that can be performed on an input device.
pub trait InputMiddlewareDeviceAction: Send + Sync {
    /// Press a key
    fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError>;
    /// Release a key
    fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError>;
    /// click the mouse left
    fn mouse_left_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError>;
    /// click the mouse right
    fn mouse_right_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError>;
    /// click the mouse middle
    fn mouse_middle_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError>;
    /// click the mouse side1
    fn mouse_side1_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError>;
    /// click the mouse side2
    fn mouse_side2_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError>;
    /// click the mouse wheel
    fn mouse_wheel_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError>;
    /// Move the mouse wheel.
    fn mouse_wheel(&mut self, state: MwheelState) -> Result<(), InputMiddlewareSendError>;
    /// Move the mouse to the given position relative.
    fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError>;
}
