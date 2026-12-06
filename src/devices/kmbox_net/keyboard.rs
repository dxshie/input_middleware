use crate::keyboardkeys::KeyboardKey;

impl KeyboardKey {
    /// The HID usage code the KMBox Net expects. Same as [`KeyboardKey::hid_usage`].
    pub fn as_kmbox_net_u8(&self) -> u8 {
        self.hid_usage()
    }
}
