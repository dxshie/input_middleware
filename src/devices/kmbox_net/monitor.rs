use std::{io, net::UdpSocket, time::Duration};

use super::protocol::button;
use crate::hid::modifier_bit;
use crate::keyboardkeys::KeyboardKey;

/// Receives the state of the physical mouse and keyboard plugged into the box.
///
/// Created by [`KMBoxNet::monitor`](super::KMBoxNet::monitor). The box sends a report to
/// this socket whenever the physical input changes. If none arrive, check the firewall.
#[derive(Debug)]
pub struct KMBoxNetMonitor {
    socket: UdpSocket,
}

impl KMBoxNetMonitor {
    pub(crate) fn new(socket: UdpSocket) -> Self {
        Self { socket }
    }

    /// Wait for the next report. Fails with `WouldBlock`/`TimedOut` after the read timeout.
    pub fn recv(&self) -> io::Result<MonitorReport> {
        let mut buf = [0u8; 1024];
        loop {
            let n = self.socket.recv(&mut buf)?;
            match MonitorReport::parse(&buf[..n]) {
                Some(report) => return Ok(report),
                None => log::debug!("ignoring {n}-byte datagram on the monitor socket"),
            }
        }
    }

    /// `None` blocks until a report arrives.
    pub fn set_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.socket.set_read_timeout(timeout)
    }

    pub fn local_addr(&self) -> io::Result<std::net::SocketAddr> {
        self.socket.local_addr()
    }
}

/// One report from the box: the physical mouse followed by the physical keyboard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MonitorReport {
    pub mouse: MonitorMouse,
    pub keyboard: MonitorKeyboard,
}

/// `standard_mouse_report_t` (packed, 8 bytes).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MonitorMouse {
    pub report_id: u8,
    pub buttons: u8,
    pub x: i16,
    pub y: i16,
    pub wheel: i16,
}

/// `standard_keyboard_report_t` (packed, 12 bytes).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MonitorKeyboard {
    pub report_id: u8,
    /// Modifier bits, bit 0 = left ctrl ... bit 7 = right GUI.
    pub modifiers: u8,
    /// HID usage codes of held keys, 0 = empty.
    pub keys: [u8; 10],
}

pub(crate) const REPORT_LEN: usize = 20;

impl MonitorReport {
    pub fn parse(buf: &[u8]) -> Option<Self> {
        let buf: &[u8; REPORT_LEN] = buf.get(..REPORT_LEN)?.try_into().ok()?;
        let i16_at = |i: usize| i16::from_le_bytes([buf[i], buf[i + 1]]);
        Some(Self {
            mouse: MonitorMouse {
                report_id: buf[0],
                buttons: buf[1],
                x: i16_at(2),
                y: i16_at(4),
                wheel: i16_at(6),
            },
            keyboard: MonitorKeyboard {
                report_id: buf[8],
                modifiers: buf[9],
                keys: buf[10..20].try_into().ok()?,
            },
        })
    }
}

impl MonitorMouse {
    pub fn left(&self) -> bool {
        self.buttons & button::LEFT != 0
    }
    pub fn right(&self) -> bool {
        self.buttons & button::RIGHT != 0
    }
    pub fn middle(&self) -> bool {
        self.buttons & button::MIDDLE != 0
    }
    pub fn side1(&self) -> bool {
        self.buttons & button::SIDE1 != 0
    }
    pub fn side2(&self) -> bool {
        self.buttons & button::SIDE2 != 0
    }
}

impl MonitorKeyboard {
    pub fn is_pressed(&self, key: KeyboardKey) -> bool {
        let hid = key.hid_usage();
        match modifier_bit(hid) {
            Some(bit) => self.modifiers & bit != 0,
            None => hid != 0 && self.keys.contains(&hid),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_packed_report() {
        let mut buf = [0u8; 24];
        buf[0] = 1;
        buf[1] = button::LEFT | button::SIDE1;
        buf[2..4].copy_from_slice(&(-5i16).to_le_bytes());
        buf[4..6].copy_from_slice(&300i16.to_le_bytes());
        buf[6..8].copy_from_slice(&(-1i16).to_le_bytes());
        buf[8] = 2;
        buf[9] = 0x02 | 0x40; // left shift, right alt
        buf[10] = 0x04; // a
        buf[11] = 0x2C; // space

        let report = MonitorReport::parse(&buf).unwrap();
        assert_eq!(
            report.mouse,
            MonitorMouse {
                report_id: 1,
                buttons: 0x09,
                x: -5,
                y: 300,
                wheel: -1
            }
        );
        assert!(report.mouse.left() && report.mouse.side1());
        assert!(!report.mouse.right() && !report.mouse.middle() && !report.mouse.side2());

        let kb = report.keyboard;
        assert!(kb.is_pressed(KeyboardKey::KEY_A));
        assert!(kb.is_pressed(KeyboardKey::KEY_SPACEBAR));
        assert!(kb.is_pressed(KeyboardKey::KEY_LEFTSHIFT));
        assert!(kb.is_pressed(KeyboardKey::KEY_RIGHTALT));
        assert!(!kb.is_pressed(KeyboardKey::KEY_B));
        assert!(!kb.is_pressed(KeyboardKey::KEY_LEFTCONTROL));
        assert!(!kb.is_pressed(KeyboardKey::KEY_NONE));
    }

    #[test]
    fn rejects_short_datagram() {
        assert_eq!(MonitorReport::parse(&[0; REPORT_LEN - 1]), None);
    }
}
