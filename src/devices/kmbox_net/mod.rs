//! KMBox Net: a USB passthrough box controlled over UDP.
//!
//! Protocol reference: <https://github.com/kvmaibox/kmboxnet> (`c++_demo/NetConfig`).

use std::{
    io,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket},
    time::Duration,
};

use log::{debug, info, trace, warn};

use crate::{
    button_state::{ButtonState, MwheelState},
    errors::InputMiddlewareSendError,
    keyboardkeys::KeyboardKey,
    InputMiddlewareDeviceAction,
};

use errors::{KMBoxNetConnectionError, KMBoxNetSendError};
use protocol::{button, Cmd, Head, KeyboardReport, MouseReport, Payload, MAX_PACKET_LEN};

pub mod errors;
mod keyboard;
mod monitor;
mod protocol;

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
    mac: u32,
    index: u32,
    buttons: u8,
    keyboard: KeyboardReport,
    mouse_mask: u8,
    timeout: Duration,
}

impl KMBoxNet {
    pub fn new(config: KMBoxNetConfig) -> Result<Self, KMBoxNetConnectionError> {
        let mac = protocol::parse_uuid(&config.uuid).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "KMBox Net uuid must be the 8 hex digits shown on the box, got {:?}",
                    config.uuid
                ),
            )
        })?;
        let addr = (config.ip.as_str(), config.port)
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "{}:{} did not resolve to an address",
                        config.ip, config.port
                    ),
                )
            })?;

        let local: SocketAddr = match addr {
            SocketAddr::V4(_) => (Ipv4Addr::UNSPECIFIED, 0).into(),
            SocketAddr::V6(_) => (Ipv6Addr::UNSPECIFIED, 0).into(),
        };
        let socket = UdpSocket::bind(local)?;
        // Connecting a UDP socket makes the OS drop datagrams from anyone but the box.
        socket.connect(addr)?;
        socket.set_read_timeout(Some(config.timeout))?;
        socket.set_write_timeout(Some(config.timeout))?;

        let km = Self {
            socket,
            mac,
            index: 0,
            buttons: 0,
            keyboard: KeyboardReport::default(),
            mouse_mask: 0,
            timeout: config.timeout,
        };
        let head = Head {
            mac,
            rand: rand::random(),
            indexpts: 0,
            cmd: Cmd::Connect as u32,
        };
        km.transact(head, Payload::None)
            .map_err(|e| match e.kind() {
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("no reply from KMBox Net at {addr}; check ip, port and uuid"),
                ),
                _ => e,
            })?;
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
        let hid = key_code(key)?;
        self.keyboard.press(hid);
        self.keyboard_command()
    }

    pub fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), KMBoxNetSendError> {
        let hid = key_code(key)?;
        self.keyboard.release(hid);
        self.keyboard_command()
    }

    pub fn mouse_left_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        self.button(Cmd::MouseLeft, button::LEFT, state.into())
    }

    pub fn mouse_right_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        self.button(Cmd::MouseRight, button::RIGHT, state.into())
    }

    pub fn mouse_middle_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        self.button(Cmd::MouseMiddle, button::MIDDLE, state.into())
    }

    /// Back / "mouse 4".
    pub fn mouse_side1_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        // The vendor library sends side buttons with the right-button command code;
        // the box acts on the button bits.
        self.button(Cmd::MouseRight, button::SIDE1, state.into())
    }

    /// Forward / "mouse 5".
    pub fn mouse_side2_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxNetSendError> {
        self.button(Cmd::MouseRight, button::SIDE2, state.into())
    }

    /// Scroll the wheel; positive is up.
    pub fn mouse_wheel(&mut self, state: impl Into<MwheelState>) -> Result<(), KMBoxNetSendError> {
        let wheel: i32 = state.into().into();
        self.mouse_command(
            Cmd::MouseWheel,
            rand::random(),
            MouseReport {
                wheel,
                ..self.mouse_report()
            },
        )
    }

    /// Move the mouse relative to its current position in one step. +x is right, +y is down.
    pub fn mouse_move(&mut self, position: impl Into<[i32; 2]>) -> Result<(), KMBoxNetSendError> {
        let [x, y] = position.into();
        self.mouse_command(
            Cmd::MouseMove,
            rand::random(),
            MouseReport {
                x,
                y,
                ..self.mouse_report()
            },
        )
    }

    /// Move relative to the current position, letting the box spread the movement over
    /// roughly `duration` so it looks like a human moved the mouse.
    pub fn mouse_move_auto(
        &mut self,
        position: impl Into<[i32; 2]>,
        duration: Duration,
    ) -> Result<(), KMBoxNetSendError> {
        let [x, y] = position.into();
        self.mouse_command(
            Cmd::MouseAutoMove,
            millis(duration),
            MouseReport {
                x,
                y,
                ..self.mouse_report()
            },
        )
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
        let [x, y] = position.into();
        self.mouse_command(
            Cmd::BezierMove,
            millis(duration),
            MouseReport {
                x,
                y,
                points: [control1[0], control1[1], control2[0], control2[1]],
                ..self.mouse_report()
            },
        )
    }

    /// Make the box ignore parts of the physical mouse, see [`mouse_mask`].
    /// Replaces the previous mouse mask.
    pub fn mask_mouse(&mut self, mask: u8) -> Result<(), KMBoxNetSendError> {
        self.mouse_mask = mask;
        self.command(Cmd::MaskMouse, mask.into(), Payload::None)
    }

    /// Make the box ignore a key on the physical keyboard.
    pub fn mask_keyboard_key(&mut self, key: KeyboardKey) -> Result<(), KMBoxNetSendError> {
        let rand = u32::from(self.mouse_mask) | u32::from(key_code(key)?) << 8;
        self.command(Cmd::MaskMouse, rand, Payload::None)
    }

    /// Stop ignoring a key on the physical keyboard.
    pub fn unmask_keyboard_key(&mut self, key: KeyboardKey) -> Result<(), KMBoxNetSendError> {
        let rand = u32::from(self.mouse_mask) | u32::from(key_code(key)?) << 8;
        self.command(Cmd::UnmaskAll, rand, Payload::None)
    }

    /// Remove all masks set with [`mask_mouse`](Self::mask_mouse) and
    /// [`mask_keyboard_key`](Self::mask_keyboard_key).
    pub fn unmask_all(&mut self) -> Result<(), KMBoxNetSendError> {
        self.mouse_mask = 0;
        self.command(Cmd::UnmaskAll, 0, Payload::None)
    }

    /// Ask the box to send the state of its physical mouse and keyboard to UDP `port`
    /// on this machine, and return a socket listening there.
    pub fn monitor(&mut self, port: u16) -> Result<KMBoxNetMonitor, KMBoxNetConnectionError> {
        if port == 0 {
            return Err(KMBoxNetConnectionError(io::Error::new(
                io::ErrorKind::InvalidInput,
                "monitor port must not be 0",
            )));
        }
        // Bind before enabling so no report is lost.
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_read_timeout(Some(self.timeout))?;
        self.command(Cmd::Monitor, u32::from(port) | 0xaa55 << 16, Payload::None)?;
        debug!("KMBox Net monitor enabled on port {port}");
        Ok(KMBoxNetMonitor::new(socket))
    }

    /// Tell the box to stop sending monitor reports.
    pub fn stop_monitor(&mut self) -> Result<(), KMBoxNetSendError> {
        self.command(Cmd::Monitor, 0, Payload::None)
    }

    /// Reboot the box. The connection is unusable afterwards.
    pub fn reboot(mut self) -> Result<(), KMBoxNetSendError> {
        debug!("rebooting KMBox Net");
        self.command(Cmd::Reboot, rand::random(), Payload::None)
    }

    fn mouse_report(&self) -> MouseReport {
        MouseReport {
            buttons: self.buttons,
            ..Default::default()
        }
    }

    fn button(&mut self, cmd: Cmd, bit: u8, state: ButtonState) -> Result<(), KMBoxNetSendError> {
        match state {
            ButtonState::Pressed => self.buttons |= bit,
            ButtonState::Released => self.buttons &= !bit,
        }
        self.mouse_command(cmd, rand::random(), self.mouse_report())
    }

    fn mouse_command(
        &mut self,
        cmd: Cmd,
        rand: u32,
        report: MouseReport,
    ) -> Result<(), KMBoxNetSendError> {
        self.command(cmd, rand, Payload::Mouse(report))
    }

    fn keyboard_command(&mut self) -> Result<(), KMBoxNetSendError> {
        self.command(
            Cmd::KeyboardAll,
            rand::random(),
            Payload::Keyboard(self.keyboard),
        )
    }

    fn command(&mut self, cmd: Cmd, rand: u32, payload: Payload) -> Result<(), KMBoxNetSendError> {
        self.index = self.index.wrapping_add(1);
        let head = Head {
            mac: self.mac,
            rand,
            indexpts: self.index,
            cmd: cmd as u32,
        };
        Ok(self.transact(head, payload)?)
    }

    /// Send one packet and wait for the box's reply to it.
    fn transact(&self, head: Head, payload: Payload) -> io::Result<()> {
        let mut buf = [0u8; MAX_PACKET_LEN];
        let len = protocol::encode(&head, payload, &mut buf);
        trace!("KMBox Net send {head:x?} {payload:?}");
        self.socket.send(&buf[..len])?;

        let mut reply = [0u8; 1024];
        loop {
            let n = self.socket.recv(&mut reply)?;
            let Some(got) = Head::parse(&reply[..n]) else {
                warn!("ignoring {n}-byte reply from KMBox Net");
                continue;
            };
            // A reply that arrives after its command timed out would otherwise be taken
            // as the reply to the next command.
            let behind = head.indexpts.wrapping_sub(got.indexpts);
            if behind != 0 && behind <= u32::MAX / 2 {
                debug!("discarding stale KMBox Net reply {got:x?}");
                continue;
            }
            if got.cmd != head.cmd || got.indexpts != head.indexpts {
                // The vendor library accepts any reply; do the same but make it visible.
                warn!("KMBox Net reply {got:x?} does not match request {head:x?}");
            }
            return Ok(());
        }
    }
}

fn key_code(key: KeyboardKey) -> Result<u8, KMBoxNetSendError> {
    match key.as_kmbox_net_u8() {
        // HID usages 0..=3 are "no key" and error states, not keys.
        0..=3 => Err(KMBoxNetSendError(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{key:?} is not a key"),
        ))),
        hid => Ok(hid),
    }
}

fn millis(duration: Duration) -> u32 {
    duration.as_millis().try_into().unwrap_or(u32::MAX)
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
