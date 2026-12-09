//! I/O-free KMBox Net session state shared by the blocking and async connections:
//! sequence numbers, held buttons/keys, masks, packet building and reply checks.

use std::{io, net::SocketAddr, time::Duration};

use log::{debug, trace, warn};

use super::{
    protocol::{self, button, Cmd, Head, KeyboardReport, MouseReport, Payload, MAX_PACKET_LEN},
    KMBoxNetConfig,
};
use crate::{button_state::ButtonState, hid, keyboardkeys::KeyboardKey};

#[derive(Debug, Clone, Copy)]
pub(crate) enum MouseButton {
    Left,
    Right,
    Middle,
    Side1,
    Side2,
}

impl MouseButton {
    fn cmd_and_bit(self) -> (Cmd, u8) {
        match self {
            Self::Left => (Cmd::MouseLeft, button::LEFT),
            Self::Right => (Cmd::MouseRight, button::RIGHT),
            Self::Middle => (Cmd::MouseMiddle, button::MIDDLE),
            // The vendor library sends side buttons with the right-button command code;
            // the box acts on the button bits.
            Self::Side1 => (Cmd::MouseRight, button::SIDE1),
            Self::Side2 => (Cmd::MouseRight, button::SIDE2),
        }
    }
}

/// One encoded request.
pub(crate) struct Packet {
    pub head: Head,
    buf: [u8; MAX_PACKET_LEN],
    len: usize,
}

impl Packet {
    fn new(head: Head, payload: Payload) -> Self {
        let mut buf = [0u8; MAX_PACKET_LEN];
        let len = protocol::encode(&head, payload, &mut buf);
        trace!("KMBox Net packet {head:x?} {payload:?}");
        Self { head, buf, len }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

#[derive(Debug)]
pub(crate) struct Session {
    mac: u32,
    index: u32,
    buttons: u8,
    keyboard: KeyboardReport,
    mouse_mask: u8,
}

impl Session {
    pub fn new(mac: u32) -> Self {
        Self {
            mac,
            index: 0,
            buttons: 0,
            keyboard: KeyboardReport::default(),
            mouse_mask: 0,
        }
    }

    pub fn connect(&self) -> Packet {
        Packet::new(
            Head {
                mac: self.mac,
                rand: rand::random(),
                indexpts: 0,
                cmd: Cmd::Connect as u32,
            },
            Payload::None,
        )
    }

    fn command(&mut self, cmd: Cmd, rand: u32, payload: Payload) -> Packet {
        self.index = self.index.wrapping_add(1);
        Packet::new(
            Head {
                mac: self.mac,
                rand,
                indexpts: self.index,
                cmd: cmd as u32,
            },
            payload,
        )
    }

    fn mouse(&mut self, cmd: Cmd, rand: u32, report: MouseReport) -> Packet {
        self.command(cmd, rand, Payload::Mouse(report))
    }

    fn report(&self) -> MouseReport {
        MouseReport {
            buttons: self.buttons,
            ..Default::default()
        }
    }

    pub fn button(&mut self, button: MouseButton, state: ButtonState) -> Packet {
        let (cmd, bit) = button.cmd_and_bit();
        match state {
            ButtonState::Pressed => self.buttons |= bit,
            ButtonState::Released => self.buttons &= !bit,
        }
        self.mouse(cmd, rand::random(), self.report())
    }

    pub fn wheel(&mut self, wheel: i32) -> Packet {
        let report = MouseReport {
            wheel,
            ..self.report()
        };
        self.mouse(Cmd::MouseWheel, rand::random(), report)
    }

    pub fn mouse_move(&mut self, [x, y]: [i32; 2]) -> Packet {
        let report = MouseReport {
            x,
            y,
            ..self.report()
        };
        self.mouse(Cmd::MouseMove, rand::random(), report)
    }

    pub fn mouse_move_auto(&mut self, [x, y]: [i32; 2], duration: Duration) -> Packet {
        let report = MouseReport {
            x,
            y,
            ..self.report()
        };
        self.mouse(Cmd::MouseAutoMove, millis(duration), report)
    }

    pub fn mouse_move_bezier(
        &mut self,
        [x, y]: [i32; 2],
        duration: Duration,
        control1: [i32; 2],
        control2: [i32; 2],
    ) -> Packet {
        let report = MouseReport {
            x,
            y,
            points: [control1[0], control1[1], control2[0], control2[1]],
            ..self.report()
        };
        self.mouse(Cmd::BezierMove, millis(duration), report)
    }

    pub fn key_down(&mut self, key: KeyboardKey) -> io::Result<Packet> {
        self.keyboard.press(key_code(key)?);
        Ok(self.command(
            Cmd::KeyboardAll,
            rand::random(),
            Payload::Keyboard(self.keyboard),
        ))
    }

    pub fn key_up(&mut self, key: KeyboardKey) -> io::Result<Packet> {
        self.keyboard.release(key_code(key)?);
        Ok(self.command(
            Cmd::KeyboardAll,
            rand::random(),
            Payload::Keyboard(self.keyboard),
        ))
    }

    pub fn mask_mouse(&mut self, mask: u8) -> Packet {
        self.mouse_mask = mask;
        self.command(Cmd::MaskMouse, mask.into(), Payload::None)
    }

    pub fn mask_keyboard_key(&mut self, key: KeyboardKey) -> io::Result<Packet> {
        let rand = u32::from(self.mouse_mask) | u32::from(key_code(key)?) << 8;
        Ok(self.command(Cmd::MaskMouse, rand, Payload::None))
    }

    pub fn unmask_keyboard_key(&mut self, key: KeyboardKey) -> io::Result<Packet> {
        let rand = u32::from(self.mouse_mask) | u32::from(key_code(key)?) << 8;
        Ok(self.command(Cmd::UnmaskAll, rand, Payload::None))
    }

    pub fn unmask_all(&mut self) -> Packet {
        self.mouse_mask = 0;
        self.command(Cmd::UnmaskAll, 0, Payload::None)
    }

    /// `kmNet_Trace`: the curve type in the top byte of `rand`, the step count below it.
    /// 0 steps turns the hardware correction off.
    pub fn trace(&mut self, curve: u8, steps: u8) -> Packet {
        self.command(
            Cmd::Trace,
            u32::from(curve) << 24 | u32::from(steps),
            Payload::None,
        )
    }

    pub fn monitor(&mut self, port: u16) -> io::Result<Packet> {
        if port == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "monitor port must not be 0",
            ));
        }
        Ok(self.command(Cmd::Monitor, u32::from(port) | 0xaa55 << 16, Payload::None))
    }

    pub fn stop_monitor(&mut self) -> Packet {
        self.command(Cmd::Monitor, 0, Payload::None)
    }

    pub fn reboot(&mut self) -> Packet {
        self.command(Cmd::Reboot, rand::random(), Payload::None)
    }
}

pub(crate) enum ReplyCheck {
    /// The reply to the packet that was sent.
    Accept,
    /// Not a reply to it (garbage, or a late reply to an earlier packet); keep waiting.
    Skip,
}

pub(crate) fn check_reply(sent: &Head, reply: &[u8]) -> ReplyCheck {
    let Some(got) = Head::parse(reply) else {
        warn!("ignoring {}-byte reply from KMBox Net", reply.len());
        return ReplyCheck::Skip;
    };
    // A reply that arrives after its command timed out would otherwise be taken as the
    // reply to the next command.
    let behind = sent.indexpts.wrapping_sub(got.indexpts);
    if behind != 0 && behind <= u32::MAX / 2 {
        debug!("discarding stale KMBox Net reply {got:x?}");
        return ReplyCheck::Skip;
    }
    if got.cmd != sent.cmd || got.indexpts != sent.indexpts {
        // The vendor library accepts any reply; do the same but make it visible.
        warn!("KMBox Net reply {got:x?} does not match request {sent:x?}");
    }
    ReplyCheck::Accept
}

/// The box's MAC, from the UUID in the config.
pub(crate) fn parse_uuid(config: &KMBoxNetConfig) -> io::Result<u32> {
    protocol::parse_uuid(&config.uuid).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "KMBox Net uuid must be the 8 hex digits shown on the box, got {:?}",
                config.uuid
            ),
        )
    })
}

pub(crate) fn no_address(config: &KMBoxNetConfig) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!(
            "{}:{} did not resolve to an address",
            config.ip, config.port
        ),
    )
}

/// Turn a connect timeout into an error that says what to check.
pub(crate) fn connect_error(e: io::Error, addr: SocketAddr) -> io::Error {
    match e.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => io::Error::new(
            io::ErrorKind::TimedOut,
            format!("no reply from KMBox Net at {addr}; check ip, port and uuid"),
        ),
        _ => e,
    }
}

pub(crate) fn unspecified_for(addr: SocketAddr) -> SocketAddr {
    match addr {
        SocketAddr::V4(_) => (std::net::Ipv4Addr::UNSPECIFIED, 0).into(),
        SocketAddr::V6(_) => (std::net::Ipv6Addr::UNSPECIFIED, 0).into(),
    }
}

fn key_code(key: KeyboardKey) -> io::Result<u8> {
    hid::key_code(key)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("{key:?} is not a key")))
}

fn millis(duration: Duration) -> u32 {
    duration.as_millis().try_into().unwrap_or(u32::MAX)
}
