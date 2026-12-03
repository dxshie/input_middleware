use enigo::Key;

use crate::keyboardkeys::KeyboardKey;

/// An X11 keysym (`keysymdef.h`), for keys enigo has no named variant for on Linux/BSD.
#[cfg(all(unix, not(target_os = "macos")))]
fn keysym(sym: u32) -> Key {
    Key::Other(sym)
}

impl KeyboardKey {
    /// Map a HID usage key to the enigo key that produces it.
    ///
    /// Character keys are mapped by their US-layout character, so on other layouts
    /// enigo may pick a different physical key that types that character.
    /// Returns `None` for keys that can't be simulated on this platform.
    pub fn as_enigo_key(&self) -> Option<Key> {
        Some(match self {
            Self::KEY_A => Key::Unicode('a'),
            Self::KEY_B => Key::Unicode('b'),
            Self::KEY_C => Key::Unicode('c'),
            Self::KEY_D => Key::Unicode('d'),
            Self::KEY_E => Key::Unicode('e'),
            Self::KEY_F => Key::Unicode('f'),
            Self::KEY_G => Key::Unicode('g'),
            Self::KEY_H => Key::Unicode('h'),
            Self::KEY_I => Key::Unicode('i'),
            Self::KEY_J => Key::Unicode('j'),
            Self::KEY_K => Key::Unicode('k'),
            Self::KEY_L => Key::Unicode('l'),
            Self::KEY_M => Key::Unicode('m'),
            Self::KEY_N => Key::Unicode('n'),
            Self::KEY_O => Key::Unicode('o'),
            Self::KEY_P => Key::Unicode('p'),
            Self::KEY_Q => Key::Unicode('q'),
            Self::KEY_R => Key::Unicode('r'),
            Self::KEY_S => Key::Unicode('s'),
            Self::KEY_T => Key::Unicode('t'),
            Self::KEY_U => Key::Unicode('u'),
            Self::KEY_V => Key::Unicode('v'),
            Self::KEY_W => Key::Unicode('w'),
            Self::KEY_X => Key::Unicode('x'),
            Self::KEY_Y => Key::Unicode('y'),
            Self::KEY_Z => Key::Unicode('z'),
            Self::KEY_1_EXCLAMATION_MARK => Key::Unicode('1'),
            Self::KEY_2_AT => Key::Unicode('2'),
            Self::KEY_3_NUMBER_SIGN => Key::Unicode('3'),
            Self::KEY_4_DOLLAR => Key::Unicode('4'),
            Self::KEY_5_PERCENT => Key::Unicode('5'),
            Self::KEY_6_CARET => Key::Unicode('6'),
            Self::KEY_7_AMPERSAND => Key::Unicode('7'),
            Self::KEY_8_ASTERISK => Key::Unicode('8'),
            Self::KEY_9_OPARENTHESIS => Key::Unicode('9'),
            Self::KEY_0_CPARENTHESIS => Key::Unicode('0'),
            Self::KEY_MINUS_UNDERSCORE => Key::Unicode('-'),
            Self::KEY_EQUAL_PLUS => Key::Unicode('='),
            Self::KEY_OBRACKET_AND_OBRACE => Key::Unicode('['),
            Self::KEY_CBRACKET_AND_CBRACE => Key::Unicode(']'),
            Self::KEY_BACKSLASH_VERTICAL_BAR => Key::Unicode('\\'),
            Self::KEY_SEMICOLON_COLON => Key::Unicode(';'),
            Self::KEY_SINGLE_AND_DOUBLE_QUOTE => Key::Unicode('\''),
            Self::KEY_GRAVE_ACCENT_AND_TILDE => Key::Unicode('`'),
            Self::KEY_COMMA_AND_LESS => Key::Unicode(','),
            Self::KEY_DOT_GREATER => Key::Unicode('.'),
            Self::KEY_SLASH_QUESTION => Key::Unicode('/'),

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
            Self::KEY_KEYPAD_SLASH => Key::Divide,
            Self::KEY_KEYPAD_ASTERIKS => Key::Multiply,
            Self::KEY_KEYPAD_MINUS => Key::Subtract,
            Self::KEY_KEYPAD_PLUS => Key::Add,
            Self::KEY_KEYPAD_DECIMAL_SEPARATOR_DELETE => Key::Decimal,
            Self::KEY_KEYPAD_0_INSERT => Key::Numpad0,
            Self::KEY_KEYPAD_1_END => Key::Numpad1,
            Self::KEY_KEYPAD_2_DOWN_ARROW => Key::Numpad2,
            Self::KEY_KEYPAD_3_PAGEDN => Key::Numpad3,
            Self::KEY_KEYPAD_4_LEFT_ARROW => Key::Numpad4,
            Self::KEY_KEYPAD_5 => Key::Numpad5,
            Self::KEY_KEYPAD_6_RIGHT_ARROW => Key::Numpad6,
            Self::KEY_KEYPAD_7_HOME => Key::Numpad7,
            Self::KEY_KEYPAD_8_UP_ARROW => Key::Numpad8,
            Self::KEY_KEYPAD_9_PAGEUP => Key::Numpad9,

            // Windows and Linux/BSD only.
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_F21 => Key::F21,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_F22 => Key::F22,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_F23 => Key::F23,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_F24 => Key::F24,
            #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
            Self::KEY_PRINTSCREEN => Key::PrintScr,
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

            // Windows only.
            #[cfg(target_os = "windows")]
            Self::KEY_SCROLL_LOCK | Self::KEY_LOCKING_SCROLL_LOCK => Key::Scroll,
            #[cfg(target_os = "windows")]
            Self::KEY_APPLICATION => Key::Apps,
            #[cfg(target_os = "windows")]
            Self::KEY_RIGHTALT => Key::RMenu,
            #[cfg(target_os = "windows")]
            Self::KEY_RIGHT_GUI => Key::RWin,
            // Windows has no separate keypad-enter virtual key.
            #[cfg(target_os = "windows")]
            Self::KEY_KEYPAD_ENTER => Key::Return,

            // Linux/BSD only.
            #[cfg(all(unix, not(target_os = "macos")))]
            Self::KEY_SCROLL_LOCK | Self::KEY_LOCKING_SCROLL_LOCK => Key::ScrollLock,
            #[cfg(all(unix, not(target_os = "macos")))]
            Self::KEY_SYSREQ => Key::SysReq,
            #[cfg(all(unix, not(target_os = "macos")))]
            Self::KEY_UNDO => Key::Undo,
            #[cfg(all(unix, not(target_os = "macos")))]
            Self::KEY_FIND => Key::Find,
            #[cfg(all(unix, not(target_os = "macos")))]
            Self::KEY_APPLICATION => keysym(0xff67), // Menu
            #[cfg(all(unix, not(target_os = "macos")))]
            Self::KEY_RIGHTALT => keysym(0xffea), // Alt_R
            #[cfg(all(unix, not(target_os = "macos")))]
            Self::KEY_RIGHT_GUI => keysym(0xffec), // Super_R
            #[cfg(all(unix, not(target_os = "macos")))]
            Self::KEY_KEYPAD_ENTER => keysym(0xff8d), // KP_Enter
            #[cfg(all(unix, not(target_os = "macos")))]
            Self::KEY_KEYPAD_EQUAL | Self::KEY_KEYPAD_EQUAL_SIGN => keysym(0xffbd), // KP_Equal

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
            (KeyboardKey::KEY_KEYPAD_0_INSERT, Key::Numpad0),
            (KeyboardKey::KEY_KEYPAD_9_PAGEUP, Key::Numpad9),
            (KeyboardKey::KEY_KEYPAD_PLUS, Key::Add),
            (
                KeyboardKey::KEY_KEYPAD_DECIMAL_SEPARATOR_DELETE,
                Key::Decimal,
            ),
        ];
        for (key, expected) in cases {
            assert_eq!(key.as_enigo_key(), Some(expected), "{key:?}");
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn maps_linux_only_keys() {
        let cases = [
            (KeyboardKey::KEY_KEYPAD_ENTER, Key::Other(0xff8d)),
            (KeyboardKey::KEY_RIGHTALT, Key::Other(0xffea)),
            (KeyboardKey::KEY_RIGHT_GUI, Key::Other(0xffec)),
            (KeyboardKey::KEY_SCROLL_LOCK, Key::ScrollLock),
            (KeyboardKey::KEY_PRINTSCREEN, Key::PrintScr),
            (KeyboardKey::KEY_INSERT, Key::Insert),
        ];
        for (key, expected) in cases {
            assert_eq!(key.as_enigo_key(), Some(expected), "{key:?}");
        }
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
