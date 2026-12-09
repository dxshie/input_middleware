//! Wire format of the kmboxNet UDP protocol.
//!
//! Mirrors the vendor library (<https://github.com/kvmaibox/kmboxnet>,
//! `c++_demo/NetConfig/kmboxNet.{h,cpp}`). Every packet starts with a 16-byte
//! header; mouse and keyboard commands append their full report. All integers
//! are little-endian, as the vendor library sends its structs raw from x86.

/// Command codes (`cmd_*` in `kmboxNet.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Cmd {
    Connect = 0xaf3c_2828,
    MouseMove = 0xaede_7345,
    MouseLeft = 0x9823_ae8d,
    MouseMiddle = 0x97a3_ae8d,
    MouseRight = 0x238d_8212,
    MouseWheel = 0xffee_ad38,
    MouseAutoMove = 0xaede_7346,
    KeyboardAll = 0x123c_2c2f,
    Reboot = 0xaa88_55aa,
    BezierMove = 0xa238_455a,
    Monitor = 0x2738_8020,
    MaskMouse = 0x2323_4343,
    UnmaskAll = 0x2334_4343,
    /// `cmd_trace_enable`: the box's hardware curve correction (`kmNet_Trace`).
    Trace = 0xbbcd_ddac,
}

pub(crate) const HEAD_LEN: usize = 16;
/// `soft_mouse_t`: button, x, y, wheel and ten control points, all `int`.
pub(crate) const MOUSE_LEN: usize = 4 * 14;
/// `soft_keyboard_t`: modifier byte, reserved byte, ten key slots.
pub(crate) const KEYBOARD_LEN: usize = 12;
pub(crate) const MAX_PACKET_LEN: usize = HEAD_LEN + MOUSE_LEN;

/// Mouse button bits, shared by commands, physical-input masking and monitor reports.
pub(crate) mod button {
    pub const LEFT: u8 = 0x01;
    pub const RIGHT: u8 = 0x02;
    pub const MIDDLE: u8 = 0x04;
    pub const SIDE1: u8 = 0x08;
    pub const SIDE2: u8 = 0x10;
}

/// `cmd_head_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Head {
    /// The box's UUID, as shown on its display.
    pub mac: u32,
    /// Random value, or a command argument for header-only commands.
    pub rand: u32,
    /// Sequence number; the box echoes it in its reply.
    pub indexpts: u32,
    pub cmd: u32,
}

impl Head {
    pub fn parse(buf: &[u8]) -> Option<Self> {
        let word = |i: usize| -> Option<u32> {
            Some(u32::from_le_bytes(
                buf.get(i * 4..i * 4 + 4)?.try_into().ok()?,
            ))
        };
        Some(Self {
            mac: word(0)?,
            rand: word(1)?,
            indexpts: word(2)?,
            cmd: word(3)?,
        })
    }

    fn write(&self, buf: &mut [u8]) {
        for (i, word) in [self.mac, self.rand, self.indexpts, self.cmd]
            .into_iter()
            .enumerate()
        {
            buf[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
    }
}

/// `soft_mouse_t`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct MouseReport {
    pub buttons: u8,
    pub x: i32,
    pub y: i32,
    pub wheel: i32,
    /// Bezier control points: x1, y1, x2, y2.
    pub points: [i32; 4],
}

impl MouseReport {
    fn write(&self, buf: &mut [u8]) {
        let mut ints = [0i32; 14];
        ints[0] = self.buttons.into();
        ints[1] = self.x;
        ints[2] = self.y;
        ints[3] = self.wheel;
        ints[4..8].copy_from_slice(&self.points);
        for (i, v) in ints.into_iter().enumerate() {
            buf[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
}
pub(crate) use crate::hid::KeyboardReport;

/// `soft_keyboard_t`: modifier byte, reserved byte, ten key slots.
fn write_keyboard(report: &KeyboardReport, buf: &mut [u8]) {
    buf[0] = report.modifiers;
    buf[1] = 0;
    buf[2..12].copy_from_slice(&report.keys);
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Payload {
    None,
    Mouse(MouseReport),
    Keyboard(KeyboardReport),
}

/// Serialize a packet into `buf`, returning its length.
pub(crate) fn encode(head: &Head, payload: Payload, buf: &mut [u8; MAX_PACKET_LEN]) -> usize {
    head.write(&mut buf[..HEAD_LEN]);
    match payload {
        Payload::None => HEAD_LEN,
        Payload::Mouse(report) => {
            report.write(&mut buf[HEAD_LEN..HEAD_LEN + MOUSE_LEN]);
            HEAD_LEN + MOUSE_LEN
        }
        Payload::Keyboard(report) => {
            write_keyboard(&report, &mut buf[HEAD_LEN..HEAD_LEN + KEYBOARD_LEN]);
            HEAD_LEN + KEYBOARD_LEN
        }
    }
}

/// Parse the UUID shown on the box's display: its first 8 hex digits.
pub(crate) fn parse_uuid(uuid: &str) -> Option<u32> {
    let digits = uuid.trim().get(..8)?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uuid_like_vendor_str_to_hex() {
        assert_eq!(parse_uuid("4e5c5a9b"), Some(0x4e5c_5a9b));
        assert_eq!(parse_uuid(" 4E5C5A9B "), Some(0x4e5c_5a9b));
        // The vendor library only reads the first 8 digits.
        assert_eq!(parse_uuid("4E5C5A9B77"), Some(0x4e5c_5a9b));
        assert_eq!(parse_uuid("4E5C5A9"), None);
        assert_eq!(parse_uuid("XXXXXXXX"), None);
        assert_eq!(parse_uuid("+E5C5A9B"), None);
    }

    #[test]
    fn mouse_packet_layout() {
        let head = Head {
            mac: 0x1122_3344,
            rand: 7,
            indexpts: 2,
            cmd: Cmd::MouseMove as u32,
        };
        let report = MouseReport {
            buttons: button::LEFT | button::SIDE2,
            x: -3,
            y: 4,
            wheel: 0,
            points: [1, 2, 3, 4],
        };
        let mut buf = [0; MAX_PACKET_LEN];
        let len = encode(&head, Payload::Mouse(report), &mut buf);
        assert_eq!(len, 72);
        assert_eq!(&buf[..4], &[0x44, 0x33, 0x22, 0x11]);
        assert_eq!(&buf[12..16], &(Cmd::MouseMove as u32).to_le_bytes());
        assert_eq!(&buf[16..20], &0x11i32.to_le_bytes());
        assert_eq!(&buf[20..24], &(-3i32).to_le_bytes());
        assert_eq!(&buf[24..28], &4i32.to_le_bytes());
        assert_eq!(
            &buf[32..48],
            &[1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0]
        );
        assert!(buf[48..72].iter().all(|&b| b == 0));
        assert_eq!(Head::parse(&buf[..len]), Some(head));
    }

    #[test]
    fn keyboard_packet_layout() {
        let mut kb = KeyboardReport::default();
        kb.press(0x04);
        kb.press(0xE7);
        let head = Head {
            mac: 0,
            rand: 0,
            indexpts: 0,
            cmd: 0,
        };
        let mut buf = [0; MAX_PACKET_LEN];
        assert_eq!(encode(&head, Payload::Keyboard(kb), &mut buf), 28);
        assert_eq!(buf[16], 0x80);
        assert_eq!(buf[17], 0);
        assert_eq!(&buf[18..28], &[0x04, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
}
