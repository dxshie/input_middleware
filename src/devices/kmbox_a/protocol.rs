//! Report format of the KMBox A, after the vendor library
//! (<https://github.com/kvmaibox/kmboxA>, `kmboxdll/kmboxApi.cpp`).
//!
//! Every command is one 65-byte HID output report on the vendor interface: the HID
//! report ID (0), a sync byte, a 3-byte command header, then the command data.
//! Multi-byte values are little-endian.

use crate::hid::KeyboardReport;

/// Report ID byte + 64 bytes of data.
pub(crate) const REPORT_LEN: usize = 65;
/// The usage page of the box's vendor (command) interface.
pub(crate) const VENDOR_USAGE_PAGE: u16 = 0xFF00;

const SYNC: u8 = 0xBB;
const KEYBOARD_HEAD: [u8; 5] = [0x00, SYNC, 0x02, 0x0C, 0x01];
const MOUSE_HEAD: [u8; 5] = [0x00, SYNC, 0x03, 0x07, 0x02];

/// Mouse button bits. Note middle and right are swapped compared to the KMBox Net.
pub(crate) mod button {
    pub const LEFT: u8 = 0x01;
    pub const MIDDLE: u8 = 0x02;
    pub const RIGHT: u8 = 0x04;
    pub const SIDE1: u8 = 0x08;
    pub const SIDE2: u8 = 0x10;
}

pub(crate) type Report = [u8; REPORT_LEN];

/// `mouse_t`: head, button, x, y, wheel. `x` sits at offset 6 because the C struct
/// aligns the `short` fields to 2 bytes.
pub(crate) fn mouse_report(buttons: u8, x: i16, y: i16, wheel: i8) -> Report {
    let mut r = [0; REPORT_LEN];
    r[..5].copy_from_slice(&MOUSE_HEAD);
    r[5] = buttons;
    r[6..8].copy_from_slice(&x.to_le_bytes());
    r[8..10].copy_from_slice(&y.to_le_bytes());
    r[10] = wheel as u8;
    r
}

/// `keyboard_t`: head, modifier byte, ten key slots.
pub(crate) fn keyboard_report(kb: &KeyboardReport) -> Report {
    let mut r = [0; REPORT_LEN];
    r[..5].copy_from_slice(&KEYBOARD_HEAD);
    r[5] = kb.modifiers;
    r[6..16].copy_from_slice(&kb.keys);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_report_layout() {
        let r = mouse_report(button::LEFT | button::RIGHT, -2, 300, -1);
        assert_eq!(
            &r[..11],
            &[0x00, 0xBB, 0x03, 0x07, 0x02, 0x05, 0xFE, 0xFF, 0x2C, 0x01, 0xFF]
        );
        assert!(r[11..].iter().all(|&b| b == 0));
    }

    #[test]
    fn keyboard_report_layout() {
        let mut kb = KeyboardReport::default();
        kb.press(0xE1); // left shift
        kb.press(0x04); // a
        let r = keyboard_report(&kb);
        assert_eq!(&r[..8], &[0x00, 0xBB, 0x02, 0x0C, 0x01, 0x02, 0x04, 0x00]);
        assert!(r[8..].iter().all(|&b| b == 0));
    }
}
