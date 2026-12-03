//! HID keyboard state shared by devices that take raw HID reports (KMBox Net, KMBox A).

use crate::keyboardkeys::KeyboardKey;

/// The keys a device currently reports as held, in the layout both KMBox
/// vendor libraries use: a modifier byte plus ten key slots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct KeyboardReport {
    /// Modifier bits, bit 0 = left ctrl ... bit 7 = right GUI (HID 0xE0..=0xE7).
    pub modifiers: u8,
    /// HID usage codes of held keys, packed at the front, 0 = empty.
    pub keys: [u8; 10],
}

impl KeyboardReport {
    pub fn press(&mut self, hid: u8) {
        if let Some(bit) = modifier_bit(hid) {
            self.modifiers |= bit;
        } else if !self.keys.contains(&hid) {
            match self.keys.iter().position(|&k| k == 0) {
                Some(free) => self.keys[free] = hid,
                None => {
                    // Full: drop the oldest key, like the vendor libraries.
                    self.keys.rotate_left(1);
                    self.keys[9] = hid;
                }
            }
        }
    }

    pub fn release(&mut self, hid: u8) {
        if let Some(bit) = modifier_bit(hid) {
            self.modifiers &= !bit;
        } else if let Some(i) = self.keys.iter().position(|&k| k == hid) {
            self.keys[i..].rotate_left(1);
            self.keys[9] = 0;
        }
    }
}

/// Bit for a modifier key (HID 0xE0 left ctrl ..= 0xE7 right GUI).
pub(crate) fn modifier_bit(hid: u8) -> Option<u8> {
    (0xE0..=0xE7).contains(&hid).then(|| 1 << (hid - 0xE0))
}

/// The HID usage code of a real key, or `None` for "no key" and the error states (0..=3).
pub(crate) fn key_code(key: KeyboardKey) -> Option<u8> {
    match key.hid_usage() {
        0..=3 => None,
        hid => Some(hid),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_keys_like_vendor_libraries() {
        let mut kb = KeyboardReport::default();
        kb.press(0x04); // a
        kb.press(0x05); // b
        kb.press(0x04); // already held: no duplicate
        kb.press(0xE1); // left shift
        assert_eq!(kb.modifiers, 0x02);
        assert_eq!(&kb.keys[..3], &[0x04, 0x05, 0]);

        kb.release(0x04);
        assert_eq!(&kb.keys[..2], &[0x05, 0]);
        kb.release(0xE1);
        assert_eq!(kb.modifiers, 0);

        for hid in 0x10..0x1B {
            kb.release(0x05);
            kb.press(hid);
        }
        // 11 keys pressed: the oldest one was dropped.
        assert_eq!(
            kb.keys,
            [0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A]
        );
    }

    #[test]
    fn key_code_rejects_non_keys() {
        assert_eq!(key_code(KeyboardKey::KEY_NONE), None);
        assert_eq!(key_code(KeyboardKey::KEY_ERRORUNDEFINED), None);
        assert_eq!(key_code(KeyboardKey::KEY_A), Some(0x04));
        assert_eq!(key_code(KeyboardKey::KEY_RIGHT_GUI), Some(0xE7));
    }
}
