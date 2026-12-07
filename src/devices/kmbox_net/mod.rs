//! KMBox Net: a USB passthrough box controlled over UDP.
//!
//! Protocol reference: <https://github.com/kvmaibox/kmboxnet> (`c++_demo/NetConfig`).
//! Use [`KMBoxNet`] (blocking) or, with the `tokio` feature, [`AsyncKMBoxNet`].

use std::{
    io,
    net::{Ipv4Addr, ToSocketAddrs, UdpSocket},
    time::Duration,
};

use log::{debug, info};

use crate::{
    button_state::{ButtonState, MwheelState},
    errors::InputMiddlewareSendError,
    keyboardkeys::KeyboardKey,
    InputMiddlewareDeviceAction,
};

use errors::{KMBoxNetConnectionError, KMBoxNetSendError};
use session::{MouseButton, Packet, ReplyCheck, Session};

#[cfg(feature = "tokio")]
mod async_net;
pub mod errors;
mod keyboard;
mod monitor;
mod protocol;
mod session;

#[cfg(feature = "tokio")]
pub use async_net::{AsyncKMBoxNet, AsyncKMBoxNetMonitor};
pub use monitor::{KMBoxNetMonitor, MonitorKeyboard, MonitorMouse, MonitorReport};

/// Bits for [`KMBoxNet::mask_mouse`]: which parts of the physical mouse the box ignores.
pub mod mouse_mask {
    pub const LEFT: u8 = 0x01;
    pub const RIGHT: u8 = 0x02;
    pub const MIDDLE: u8 = 0x04;
    pub const SIDE1: u8 = 0x08;
    pub const SIDE2: u8 = 0x10;
    pub const X: u8 = 0x20;
    pub const Y: u8 = 0x40;
    pub const WHEEL: u8 = 0x80;
}

/// The curve the box's hardware correction plays moves along, see [`KMBoxNet::trace`]
/// (`type` of the vendor's `kmNet_Trace`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TraceCurve {
    Bezier = 0,
    /// "Missile tracking" in the vendor library.
    Missile = 1,
    BezierRealtime = 2,
    RmRt = 3,
}

/// Most steps the box takes for [`KMBoxNet::trace`].
pub const TRACE_MAX_STEPS: u8 = 100;

#[derive(Debug, Clone)]
pub struct KMBoxNetConfig {
    pub ip: String,
    pub port: u16,
    /// The UUID shown on the box's display (8 hex digits).
    pub uuid: String,
    /// How long to wait for the box to acknowledge a command. Default is 3 seconds.
    pub timeout: Duration,
}

impl Default for KMBoxNetConfig {
    fn default() -> Self {
        Self {
            ip: "192.168.2.188".into(),
            port: 16824,
            uuid: "XXXXXXXX".into(),
            timeout: Duration::from_secs(3),
        }
    }
}

impl KMBoxNetConfig {
    pub fn default_with_uuid(uuid: &str) -> Self {
        Self::default().set_uuid(uuid.into())
    }

    pub fn new(ip: &str, port: u16, uuid: &str) -> Self {
        Self {
            ip: ip.into(),
            port,
            uuid: uuid.into(),
            ..Default::default()
        }
    }

    pub fn set_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn set_uuid(mut self, uuid: String) -> Self {
        self.uuid = uuid;
        self
    }
}

/// A connection to a KMBox Net.
///
/// Like the vendor library, this keeps the state of the simulated mouse buttons and
/// keyboard: every report sent to the box carries all currently held buttons and keys,
/// so holding left while moving or pressing several keys at once works.
///
/// Every command waits for the box's acknowledgement. If none arrives within the
/// configured timeout the command returns an error; the box may still have executed it.
#[derive(Debug)]
pub struct KMBoxNet {
    socket: UdpSocket,
    session: Session,
    timeout: Duration,
}

impl KMBoxNet {
    pub fn new(config: KMBoxNetConfig) -> Result<Self, KMBoxNetConnectionError> {
        let mac = session::parse_uuid(&config)?;
        let addr = (config.ip.as_str(), config.port)
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| session::no_address(&config))?;

        let socket = UdpSocket::bind(session::unspecified_for(addr))?;
        // Connecting a UDP socket makes the OS drop datagrams from anyone but the box.
        socket.connect(addr)?;
        socket.set_read_timeout(Some(config.timeout))?;
        socket.set_write_timeout(Some(config.timeout))?;

        let km = Self {
            socket,
            session: Session::new(mac),
            timeout: config.timeout,
        };
        km.transact(&km.session.connect())
            .map_err(|e| session::connect_error(e, addr))?;
        info!("KMBox Net connected at {addr}");
        Ok(km)
    }

    /// Set how long to wait for the box to acknowledge a command.
    pub fn set_timeout(&mut self, timeout: Duration) -> io::Result<()> {
        self.socket.set_read_timeout(Some(timeout))?;
        self.socket.set_write_timeout(Some(timeout))?;
        self.timeout = timeout;
        Ok(())
    }

    pub fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.key_down(key)?;
        self.send(packet)
    }

    pub fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.key_up(key)?;
        self.send(packet)
    }

    pub fn mouse_left_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        self.button(MouseButton::Left, state.into())
    }

    pub fn mouse_right_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        self.button(MouseButton::Right, state.into())
    }

    pub fn mouse_middle_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        self.button(MouseButton::Middle, state.into())
    }

    /// Back / "mouse 4".
    pub fn mouse_side1_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        self.button(MouseButton::Side1, state.into())
    }

    /// Forward / "mouse 5".
    pub fn mouse_side2_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        self.button(MouseButton::Side2, state.into())
    }

    /// Scroll the wheel; positive is up.
    pub fn mouse_wheel(&mut self, state: impl Into<MwheelState>) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.wheel(state.into().into());
        self.send(packet)
    }

    /// Move the mouse relative to its current position in one step. +x is right, +y is down.
    pub fn mouse_move(&mut self, position: impl Into<[i32; 2]>) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.mouse_move(position.into());
        self.send(packet)
    }

    /// Move relative to the current position, letting the box spread the movement over
    /// roughly `duration` so it looks like a human moved the mouse.
    pub fn mouse_move_auto(
        &mut self,
        position: impl Into<[i32; 2]>,
        duration: Duration,
    ) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.mouse_move_auto(position.into(), duration);
        self.send(packet)
    }

    /// Move relative to the current position along a Bezier curve with control
    /// points `control1` and `control2`, taking roughly `duration`.
    pub fn mouse_move_bezier(
        &mut self,
        position: impl Into<[i32; 2]>,
        duration: Duration,
        control1: [i32; 2],
        control2: [i32; 2],
    ) -> Result<(), KMBoxNetSendError> {
        let packet = self
            .session
            .mouse_move_bezier(position.into(), duration, control1, control2);
        self.send(packet)
    }

    /// Turn on the box's hardware curve correction (the vendor's `kmNet_Trace`): the box
    /// then plays every [`mouse_move`](Self::mouse_move) along `curve` in `steps` steps
    /// (1 to [`TRACE_MAX_STEPS`]; the vendor recommends 16 to 50) instead of in one report.
    /// More steps are smoother, but every move then takes that much longer, and the box
    /// still acknowledges a move when it receives it, not when it has played it: moves
    /// sent faster than it plays them queue up inside it.
    ///
    /// The vendor library does not say whether the box keeps this setting across
    /// connections, and it cannot be read back. Call [`trace_off`](Self::trace_off) after
    /// connecting when moves have to land at once.
    pub fn trace(&mut self, curve: TraceCurve, steps: u8) -> Result<(), KMBoxNetSendError> {
        let packet = self
            .session
            .trace(curve as u8, steps.clamp(1, TRACE_MAX_STEPS));
        self.send(packet)
    }

    /// Turn the box's hardware curve correction off: every
    /// [`mouse_move`](Self::mouse_move) goes out in one step again.
    pub fn trace_off(&mut self) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.trace(TraceCurve::Bezier as u8, 0);
        self.send(packet)
    }

    /// Make the box ignore parts of the physical mouse, see [`mouse_mask`].
    /// Replaces the previous mouse mask.
    pub fn mask_mouse(&mut self, mask: u8) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.mask_mouse(mask);
        self.send(packet)
    }

    /// Make the box ignore a key on the physical keyboard.
    pub fn mask_keyboard_key(&mut self, key: KeyboardKey) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.mask_keyboard_key(key)?;
        self.send(packet)
    }

    /// Stop ignoring a key on the physical keyboard.
    pub fn unmask_keyboard_key(&mut self, key: KeyboardKey) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.unmask_keyboard_key(key)?;
        self.send(packet)
    }

    /// Remove all masks set with [`mask_mouse`](Self::mask_mouse) and
    /// [`mask_keyboard_key`](Self::mask_keyboard_key).
    pub fn unmask_all(&mut self) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.unmask_all();
        self.send(packet)
    }

    /// Ask the box to send the state of its physical mouse and keyboard to UDP `port`
    /// on this machine, and return a socket listening there.
    pub fn monitor(&mut self, port: u16) -> Result<KMBoxNetMonitor, KMBoxNetConnectionError> {
        let packet = self.session.monitor(port)?;
        // Bind before enabling so no report is lost.
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_read_timeout(Some(self.timeout))?;
        self.send(packet)?;
        debug!("KMBox Net monitor enabled on port {port}");
        Ok(KMBoxNetMonitor::new(socket))
    }

    /// Tell the box to stop sending monitor reports.
    pub fn stop_monitor(&mut self) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.stop_monitor();
        self.send(packet)
    }

    /// Reboot the box. The connection is unusable afterwards.
    pub fn reboot(mut self) -> Result<(), KMBoxNetSendError> {
        debug!("rebooting KMBox Net");
        let packet = self.session.reboot();
        self.send(packet)
    }

    fn button(&mut self, button: MouseButton, state: ButtonState) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.button(button, state);
        self.send(packet)
    }

    fn send(&self, packet: Packet) -> Result<(), KMBoxNetSendError> {
        Ok(self.transact(&packet)?)
    }

    /// Send one packet and wait for the box's reply to it.
    fn transact(&self, packet: &Packet) -> io::Result<()> {
        self.socket.send(packet.bytes())?;
        let mut reply = [0u8; 1024];
        loop {
            let n = self.socket.recv(&mut reply)?;
            if let ReplyCheck::Accept = session::check_reply(&packet.head, &reply[..n]) {
                return Ok(());
            }
        }
    }
}

impl InputMiddlewareDeviceAction for KMBoxNet {
    fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        Ok(self.keyboard_keydown(key)?)
    }

    fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        Ok(self.keyboard_keyup(key)?)
    }

    fn mouse_left_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_left_click(state)?)
    }

    fn mouse_right_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_right_click(state)?)
    }

    fn mouse_middle_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_middle_click(state)?)
    }

    fn mouse_side1_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_side1_click(state)?)
    }

    fn mouse_side2_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_side2_click(state)?)
    }

    fn mouse_wheel_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_middle_click(state)?)
    }

    fn mouse_wheel(&mut self, state: MwheelState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_wheel(state)?)
    }

    fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_move(pos)?)
    }
}
