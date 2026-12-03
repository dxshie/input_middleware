use enigo::Key;

use crate::keyboardkeys::KeyboardKey;

/// A key enigo has no portable variant for: an X11 keysym on Linux/BSD,
/// a Windows virtual-key code on Windows. `None` where the platform has no such key.
#[allow(unused_variables)]
fn platform_key(x11_keysym: u32, windows_vk: Option<u32>) -> Option<Key> {
    #[cfg(all(unix, not(target_os = "macos")))]
    return Some(Key::Other(x11_keysym));
    #[cfg(target_os = "windows")]
    return windows_vk.map(Key::Other);
    #[cfg(not(any(target_os = "windows", all(unix, not(target_os = "macos")))))]
    return None;
}

impl KeyboardKey {
    /// Map a HID usage key to the enigo key that produces it.
    ///
    /// Character keys are mapped by their US-layout character, so on other layouts
    /// enigo may pick a different physical key that types that character.
    /// Returns `None` for keys that can't be simulated on this platform.
    pub fn as_enigo_key(&self) -> Option<Key> {
        let char_key = |c| Some(Key::Unicode(c));
        Some(match self {
            Self::KEY_A => return char_key('a'),
            Self::KEY_B => return char_key('b'),
            Self::KEY_C => return char_key('c'),
            Self::KEY_D => return char_key('d'),
            Self::KEY_E => return char_key('e'),
            Self::KEY_F => return char_key('f'),
            Self::KEY_G => return char_key('g'),
            Self::KEY_H => return char_key('h'),
            Self::KEY_I => return char_key('i'),
            Self::KEY_J => return char_key('j'),
            Self::KEY_K => return char_key('k'),
            Self::KEY_L => return char_key('l'),
            Self::KEY_M => return char_key('m'),
            Self::KEY_N => return char_key('n'),
            Self::KEY_O => return char_key('o'),
            Self::KEY_P => return char_key('p'),
            Self::KEY_Q => return char_key('q'),
            Self::KEY_R => return char_key('r'),
            Self::KEY_S => return char_key('s'),
            Self::KEY_T => return char_key('t'),
            Self::KEY_U => return char_key('u'),
            Self::KEY_V => return char_key('v'),
            Self::KEY_W => return char_key('w'),
            Self::KEY_X => return char_key('x'),
            Self::KEY_Y => return char_key('y'),
            Self::KEY_Z => return char_key('z'),
            Self::KEY_1_EXCLAMATION_MARK => return char_key('1'),
            Self::KEY_2_AT => return char_key('2'),
            Self::KEY_3_NUMBER_SIGN => return char_key('3'),
            Self::KEY_4_DOLLAR => return char_key('4'),
            Self::KEY_5_PERCENT => return char_key('5'),
            Self::KEY_6_CARET => return char_key('6'),
            Self::KEY_7_AMPERSAND => return char_key('7'),
            Self::KEY_8_ASTERISK => return char_key('8'),
            Self::KEY_9_OPARENTHESIS => return char_key('9'),
            Self::KEY_0_CPARENTHESIS => return char_key('0'),
            Self::KEY_MINUS_UNDERSCORE => return char_key('-'),
            Self::KEY_EQUAL_PLUS => return char_key('='),
            Self::KEY_OBRACKET_AND_OBRACE => return char_key('['),
            Self::KEY_CBRACKET_AND_CBRACE => return char_key(']'),
            Self::KEY_BACKSLASH_VERTICAL_BAR => return char_key('\\'),
            Self::KEY_SEMICOLON_COLON => return char_key(';'),
            Self::KEY_SINGLE_AND_DOUBLE_QUOTE => return char_key('\''),
            Self::KEY_GRAVE_ACCENT_AND_TILDE => return char_key('`'),
            Self::KEY_COMMA_AND_LESS => return char_key(','),
            Self::KEY_DOT_GREATER => return char_key('.'),
            Self::KEY_SLASH_QUESTION => return char_key('/'),

            Self::KEY_ENTER | Self::KEY_RETURN => Key::Return,
            Self::KEY_ESCAPE => Key::Escape,
            Self::KEY_BACKSPACE => Key::Backspace,
            Self::KEY_TAB => Key::Tab,
            Self::KEY_SPACEBAR => Key::Space,
            Self::KEY_CAPS_LOCK | Self::KEY_LOCKING_CAPS_LOCK => Key::CapsLock,
            Self::KEY_F1 => Key::F1,
            Self::KEY_F2 => Key::F2,
            Self::KEY_F3 => Key::F3,
            Self::KEY_F4 => Key::F4,
            Self::KEY_F5 => Key::F5,
            Self::KEY_F6 => Key::F6,
            Self::KEY_F7 => Key::F7,
            Self::KEY_F8 => Key::F8,
            Self::KEY_F9 => Key::F9,
            Self::KEY_F10 => Key::F10,
            Self::KEY_F11 => Key::F11,
            Self::KEY_F12 => Key::F12,
            Self::KEY_F13 => Key::F13,
            Self::KEY_F14 => Key::F14,
            Self::KEY_F15 => Key::F15,
            Self::KEY_F16 => Key::F16,
            Self::KEY_F17 => Key::F17,
            Self::KEY_F18 => Key::F18,
            Self::KEY_F19 => Key::F19,
            Self::KEY_F20 => Key::F20,
            Self::KEY_HOME => Key::Home,
            Self::KEY_PAGEUP => Key::PageUp,
            Self::KEY_DELETE => Key::Delete,
            Self::KEY_END1 => Key::End,
            Self::KEY_PAGEDOWN => Key::PageDown,
            Self::KEY_RIGHTARROW => Key::RightArrow,
            Self::KEY_LEFTARROW => Key::LeftArrow,
            Self::KEY_DOWNARROW => Key::DownArrow,
            Self::KEY_UPARROW => Key::UpArrow,
            Self::KEY_HELP => Key::Help,
            Self::KEY_MUTE => Key::VolumeMute,
            Self::KEY_VOLUME_UP => Key::VolumeUp,
            Self::KEY_VOLUME_DOWN => Key::VolumeDown,
            Self::KEY_LEFTCONTROL => Key::LControl,
            Self::KEY_LEFTSHIFT => Key::LShift,
            Self::KEY_LEFTALT => Key::Alt,
            Self::KEY_LEFT_GUI => Key::Meta,
            Self::KEY_RIGHTCONTROL => Key::RControl,
            Self::KEY_RIGHTSHIFT => Key::RShift,

            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_F21 => Key::F21,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_F22 => Key::F22,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_F23 => Key::F23,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_F24 => Key::F24,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_PRINTSCREEN => Key::Print,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_PAUSE => Key::Pause,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_INSERT => Key::Insert,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_KEYPAD_NUM_LOCK_AND_CLEAR | Self::KEY_LOCKING_NUM_LOCK => Key::Numlock,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_EXECUTE => Key::Execute,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_SELECT => Key::Select,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_CANCEL => Key::Cancel,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_CLEAR => Key::Clear,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_LANG1 => Key::Hangul,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_LANG2 => Key::Hanja,

            // X11 keysyms (keysymdef.h) / Windows VK_* codes.
            Self::KEY_SCROLL_LOCK | Self::KEY_LOCKING_SCROLL_LOCK => {
                return platform_key(0xff14, Some(0x91))
            }
            Self::KEY_SYSREQ => return platform_key(0xff15, None),
            Self::KEY_APPLICATION => return platform_key(0xff67, Some(0x5d)),
            Self::KEY_UNDO => return platform_key(0xff65, None),
            Self::KEY_FIND => return platform_key(0xff68, None),
            Self::KEY_RIGHTALT => return platform_key(0xffea, Some(0xa5)),
            Self::KEY_RIGHT_GUI => return platform_key(0xffec, Some(0x5c)),
            Self::KEY_KEYPAD_SLASH => return platform_key(0xffaf, Some(0x6f)),
            Self::KEY_KEYPAD_ASTERIKS => return platform_key(0xffaa, Some(0x6a)),
            Self::KEY_KEYPAD_MINUS => return platform_key(0xffad, Some(0x6d)),
            Self::KEY_KEYPAD_PLUS => return platform_key(0xffab, Some(0x6b)),
            // Windows has no distinct keypad-enter virtual key.
            Self::KEY_KEYPAD_ENTER => return platform_key(0xff8d, Some(0x0d)),
            Self::KEY_KEYPAD_EQUAL | Self::KEY_KEYPAD_EQUAL_SIGN => {
                return platform_key(0xffbd, None)
            }
            Self::KEY_KEYPAD_DECIMAL_SEPARATOR_DELETE => return platform_key(0xffae, Some(0x6e)),
            Self::KEY_KEYPAD_0_INSERT => return platform_key(0xffb0, Some(0x60)),
            Self::KEY_KEYPAD_1_END => return platform_key(0xffb1, Some(0x61)),
            Self::KEY_KEYPAD_2_DOWN_ARROW => return platform_key(0xffb2, Some(0x62)),
            Self::KEY_KEYPAD_3_PAGEDN => return platform_key(0xffb3, Some(0x63)),
            Self::KEY_KEYPAD_4_LEFT_ARROW => return platform_key(0xffb4, Some(0x64)),
            Self::KEY_KEYPAD_5 => return platform_key(0xffb5, Some(0x65)),
            Self::KEY_KEYPAD_6_RIGHT_ARROW => return platform_key(0xffb6, Some(0x66)),
            Self::KEY_KEYPAD_7_HOME => return platform_key(0xffb7, Some(0x67)),
            Self::KEY_KEYPAD_8_UP_ARROW => return platform_key(0xffb8, Some(0x68)),
            Self::KEY_KEYPAD_9_PAGEUP => return platform_key(0xffb9, Some(0x69)),

            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_portable_keys() {
        let cases = [
            (KeyboardKey::KEY_A, Key::Unicode('a')),
            (KeyboardKey::KEY_0_CPARENTHESIS, Key::Unicode('0')),
            (KeyboardKey::KEY_SLASH_QUESTION, Key::Unicode('/')),
            (KeyboardKey::KEY_ENTER, Key::Return),
            (KeyboardKey::KEY_SPACEBAR, Key::Space),
            (KeyboardKey::KEY_F12, Key::F12),
            (KeyboardKey::KEY_LEFTSHIFT, Key::LShift),
            (KeyboardKey::KEY_RIGHTCONTROL, Key::RControl),
            (KeyboardKey::KEY_UPARROW, Key::UpArrow),
        ];
        for (key, expected) in cases {
            assert_eq!(key.as_enigo_key(), Some(expected), "{key:?}");
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn maps_platform_keys_to_x11_keysyms() {
        let cases = [
            (KeyboardKey::KEY_KEYPAD_0_INSERT, 0xffb0),
            (KeyboardKey::KEY_KEYPAD_9_PAGEUP, 0xffb9),
            (KeyboardKey::KEY_KEYPAD_ENTER, 0xff8d),
            (KeyboardKey::KEY_RIGHTALT, 0xffea),
            (KeyboardKey::KEY_SCROLL_LOCK, 0xff14),
        ];
        for (key, keysym) in cases {
            assert_eq!(key.as_enigo_key(), Some(Key::Other(keysym)), "{key:?}");
        }
        assert_eq!(KeyboardKey::KEY_INSERT.as_enigo_key(), Some(Key::Insert));
    }

    #[test]
    fn unsupported_keys_are_none() {
        for key in [
            KeyboardKey::KEY_NONE,
            KeyboardKey::KEY_ERRORROLLOVER,
            KeyboardKey::KEY_KEYPAD_HEXADECIMAL,
        ] {
            assert_eq!(key.as_enigo_key(), None, "{key:?}");
        }
    }
}
