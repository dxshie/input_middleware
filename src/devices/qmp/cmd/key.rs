use serde::{Serialize, Serializer};

use crate::keyboardkeys::KeyboardKey;

macro_rules! qkeycodes {
    ($($variant:ident => $name:literal),* $(,)?) => {
        /// `QKeyCode` from the QMP schema (`qapi/ui.json`).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum QKeyCode {
            $($variant),*
        }

        impl QKeyCode {
            /// The name QEMU uses for this key on the wire.
            pub const fn as_str(&self) -> &'static str {
                match self {
                    $(Self::$variant => $name),*
                }
            }
        }
    };
}

qkeycodes! {
    Shift => "shift", ShiftR => "shift_r", Alt => "alt", AltR => "alt_r",
    Ctrl => "ctrl", CtrlR => "ctrl_r", Menu => "menu", Esc => "esc",
    Num1 => "1", Num2 => "2", Num3 => "3", Num4 => "4", Num5 => "5",
    Num6 => "6", Num7 => "7", Num8 => "8", Num9 => "9", Num0 => "0",
    Minus => "minus", Equal => "equal", Backspace => "backspace", Tab => "tab",
    Q => "q", W => "w", E => "e", R => "r", T => "t", Y => "y", U => "u",
    I => "i", O => "o", P => "p",
    BracketLeft => "bracket_left", BracketRight => "bracket_right", Ret => "ret",
    A => "a", S => "s", D => "d", F => "f", G => "g", H => "h", J => "j",
    K => "k", L => "l",
    Semicolon => "semicolon", Apostrophe => "apostrophe",
    GraveAccent => "grave_accent", Backslash => "backslash",
    Z => "z", X => "x", C => "c", V => "v", B => "b", N => "n", M => "m",
    Comma => "comma", Dot => "dot", Slash => "slash", Asterisk => "asterisk",
    Spc => "spc", CapsLock => "caps_lock",
    F1 => "f1", F2 => "f2", F3 => "f3", F4 => "f4", F5 => "f5", F6 => "f6",
    F7 => "f7", F8 => "f8", F9 => "f9", F10 => "f10", F11 => "f11", F12 => "f12",
    NumLock => "num_lock", ScrollLock => "scroll_lock",
    KpDivide => "kp_divide", KpMultiply => "kp_multiply",
    KpSubtract => "kp_subtract", KpAdd => "kp_add", KpEnter => "kp_enter",
    KpDecimal => "kp_decimal", Sysrq => "sysrq",
    Kp0 => "kp_0", Kp1 => "kp_1", Kp2 => "kp_2", Kp3 => "kp_3", Kp4 => "kp_4",
    Kp5 => "kp_5", Kp6 => "kp_6", Kp7 => "kp_7", Kp8 => "kp_8", Kp9 => "kp_9",
    Less => "less", Print => "print", Home => "home", Pgup => "pgup",
    Pgdn => "pgdn", End => "end", Left => "left", Up => "up", Down => "down",
    Right => "right", Insert => "insert", Delete => "delete",
    Stop => "stop", Again => "again", Props => "props", Undo => "undo",
    Front => "front", Copy => "copy", Open => "open", Paste => "paste",
    Find => "find", Cut => "cut", Lf => "lf", Help => "help",
    MetaL => "meta_l", MetaR => "meta_r", Compose => "compose", Pause => "pause",
    Ro => "ro", Hiragana => "hiragana", Henkan => "henkan", Yen => "yen",
    Muhenkan => "muhenkan", Katakanahiragana => "katakanahiragana",
    KpComma => "kp_comma", KpEquals => "kp_equals",
    Power => "power", Sleep => "sleep", Wake => "wake",
    Audionext => "audionext", Audioprev => "audioprev", Audiostop => "audiostop",
    Audioplay => "audioplay", Audiomute => "audiomute",
    Volumeup => "volumeup", Volumedown => "volumedown", Mediaselect => "mediaselect",
    Mail => "mail", Calculator => "calculator", Computer => "computer",
    AcHome => "ac_home", AcBack => "ac_back", AcForward => "ac_forward",
    AcRefresh => "ac_refresh", AcBookmarks => "ac_bookmarks",
    Lang1 => "lang1", Lang2 => "lang2",
    F13 => "f13", F14 => "f14", F15 => "f15", F16 => "f16", F17 => "f17",
    F18 => "f18", F19 => "f19", F20 => "f20", F21 => "f21", F22 => "f22",
    F23 => "f23", F24 => "f24",
}

impl Serialize for QKeyCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl KeyboardKey {
    /// Map a HID usage key to the QEMU key code for the same physical key.
    ///
    /// Returns `None` for keys QEMU has no key code for.
    pub fn as_qmp_qcode(&self) -> Option<QKeyCode> {
        use QKeyCode as Q;
        Some(match self {
            Self::KEY_A => Q::A,
            Self::KEY_B => Q::B,
            Self::KEY_C => Q::C,
            Self::KEY_D => Q::D,
            Self::KEY_E => Q::E,
            Self::KEY_F => Q::F,
            Self::KEY_G => Q::G,
            Self::KEY_H => Q::H,
            Self::KEY_I => Q::I,
            Self::KEY_J => Q::J,
            Self::KEY_K => Q::K,
            Self::KEY_L => Q::L,
            Self::KEY_M => Q::M,
            Self::KEY_N => Q::N,
            Self::KEY_O => Q::O,
            Self::KEY_P => Q::P,
            Self::KEY_Q => Q::Q,
            Self::KEY_R => Q::R,
            Self::KEY_S => Q::S,
            Self::KEY_T => Q::T,
            Self::KEY_U => Q::U,
            Self::KEY_V => Q::V,
            Self::KEY_W => Q::W,
            Self::KEY_X => Q::X,
            Self::KEY_Y => Q::Y,
            Self::KEY_Z => Q::Z,
            Self::KEY_1_EXCLAMATION_MARK => Q::Num1,
            Self::KEY_2_AT => Q::Num2,
            Self::KEY_3_NUMBER_SIGN => Q::Num3,
            Self::KEY_4_DOLLAR => Q::Num4,
            Self::KEY_5_PERCENT => Q::Num5,
            Self::KEY_6_CARET => Q::Num6,
            Self::KEY_7_AMPERSAND => Q::Num7,
            Self::KEY_8_ASTERISK => Q::Num8,
            Self::KEY_9_OPARENTHESIS => Q::Num9,
            Self::KEY_0_CPARENTHESIS => Q::Num0,
            Self::KEY_ENTER | Self::KEY_RETURN => Q::Ret,
            Self::KEY_ESCAPE => Q::Esc,
            Self::KEY_BACKSPACE => Q::Backspace,
            Self::KEY_TAB => Q::Tab,
            Self::KEY_SPACEBAR => Q::Spc,
            Self::KEY_MINUS_UNDERSCORE => Q::Minus,
            Self::KEY_EQUAL_PLUS => Q::Equal,
            Self::KEY_OBRACKET_AND_OBRACE => Q::BracketLeft,
            Self::KEY_CBRACKET_AND_CBRACE => Q::BracketRight,
            // HID reports the ISO "#~" key separately, but it shares a scancode with backslash.
            Self::KEY_BACKSLASH_VERTICAL_BAR | Self::KEY_NONUS_NUMBER_SIGN_TILDE => Q::Backslash,
            Self::KEY_SEMICOLON_COLON => Q::Semicolon,
            Self::KEY_SINGLE_AND_DOUBLE_QUOTE => Q::Apostrophe,
            Self::KEY_GRAVE_ACCENT_AND_TILDE => Q::GraveAccent,
            Self::KEY_COMMA_AND_LESS => Q::Comma,
            Self::KEY_DOT_GREATER => Q::Dot,
            Self::KEY_SLASH_QUESTION => Q::Slash,
            Self::KEY_CAPS_LOCK | Self::KEY_LOCKING_CAPS_LOCK => Q::CapsLock,
            Self::KEY_F1 => Q::F1,
            Self::KEY_F2 => Q::F2,
            Self::KEY_F3 => Q::F3,
            Self::KEY_F4 => Q::F4,
            Self::KEY_F5 => Q::F5,
            Self::KEY_F6 => Q::F6,
            Self::KEY_F7 => Q::F7,
            Self::KEY_F8 => Q::F8,
            Self::KEY_F9 => Q::F9,
            Self::KEY_F10 => Q::F10,
            Self::KEY_F11 => Q::F11,
            Self::KEY_F12 => Q::F12,
            Self::KEY_F13 => Q::F13,
            Self::KEY_F14 => Q::F14,
            Self::KEY_F15 => Q::F15,
            Self::KEY_F16 => Q::F16,
            Self::KEY_F17 => Q::F17,
            Self::KEY_F18 => Q::F18,
            Self::KEY_F19 => Q::F19,
            Self::KEY_F20 => Q::F20,
            Self::KEY_F21 => Q::F21,
            Self::KEY_F22 => Q::F22,
            Self::KEY_F23 => Q::F23,
            Self::KEY_F24 => Q::F24,
            Self::KEY_PRINTSCREEN => Q::Print,
            Self::KEY_SYSREQ => Q::Sysrq,
            Self::KEY_SCROLL_LOCK | Self::KEY_LOCKING_SCROLL_LOCK => Q::ScrollLock,
            Self::KEY_PAUSE => Q::Pause,
            Self::KEY_INSERT => Q::Insert,
            Self::KEY_HOME => Q::Home,
            Self::KEY_PAGEUP => Q::Pgup,
            Self::KEY_DELETE => Q::Delete,
            Self::KEY_END1 => Q::End,
            Self::KEY_PAGEDOWN => Q::Pgdn,
            Self::KEY_RIGHTARROW => Q::Right,
            Self::KEY_LEFTARROW => Q::Left,
            Self::KEY_DOWNARROW => Q::Down,
            Self::KEY_UPARROW => Q::Up,
            Self::KEY_KEYPAD_NUM_LOCK_AND_CLEAR | Self::KEY_LOCKING_NUM_LOCK => Q::NumLock,
            Self::KEY_KEYPAD_SLASH => Q::KpDivide,
            Self::KEY_KEYPAD_ASTERIKS => Q::KpMultiply,
            Self::KEY_KEYPAD_MINUS => Q::KpSubtract,
            Self::KEY_KEYPAD_PLUS => Q::KpAdd,
            Self::KEY_KEYPAD_ENTER => Q::KpEnter,
            Self::KEY_KEYPAD_1_END => Q::Kp1,
            Self::KEY_KEYPAD_2_DOWN_ARROW => Q::Kp2,
            Self::KEY_KEYPAD_3_PAGEDN => Q::Kp3,
            Self::KEY_KEYPAD_4_LEFT_ARROW => Q::Kp4,
            Self::KEY_KEYPAD_5 => Q::Kp5,
            Self::KEY_KEYPAD_6_RIGHT_ARROW => Q::Kp6,
            Self::KEY_KEYPAD_7_HOME => Q::Kp7,
            Self::KEY_KEYPAD_8_UP_ARROW => Q::Kp8,
            Self::KEY_KEYPAD_9_PAGEUP => Q::Kp9,
            Self::KEY_KEYPAD_0_INSERT => Q::Kp0,
            Self::KEY_KEYPAD_DECIMAL_SEPARATOR_DELETE => Q::KpDecimal,
            Self::KEY_KEYPAD_COMMA => Q::KpComma,
            Self::KEY_KEYPAD_EQUAL | Self::KEY_KEYPAD_EQUAL_SIGN => Q::KpEquals,
            Self::KEY_NONUS_BACK_SLASH_VERTICAL_BAR => Q::Less,
            // HID usages 0x65 and 0x74..=0x7F follow the Linux hid-input mapping.
            Self::KEY_APPLICATION => Q::Compose,
            Self::KEY_EXECUTE => Q::Open,
            Self::KEY_HELP => Q::Help,
            Self::KEY_MENU => Q::Props,
            Self::KEY_SELECT => Q::Front,
            Self::KEY_STOP => Q::Stop,
            Self::KEY_AGAIN => Q::Again,
            Self::KEY_UNDO => Q::Undo,
            Self::KEY_CUT => Q::Cut,
            Self::KEY_COPY => Q::Copy,
            Self::KEY_PASTE => Q::Paste,
            Self::KEY_FIND => Q::Find,
            Self::KEY_MUTE => Q::Audiomute,
            Self::KEY_VOLUME_UP => Q::Volumeup,
            Self::KEY_VOLUME_DOWN => Q::Volumedown,
            Self::KEY_POWER => Q::Power,
            Self::KEY_INTERNATIONAL1 => Q::Ro,
            Self::KEY_INTERNATIONAL2 => Q::Katakanahiragana,
            Self::KEY_INTERNATIONAL3 => Q::Yen,
            Self::KEY_INTERNATIONAL4 => Q::Henkan,
            Self::KEY_INTERNATIONAL5 => Q::Muhenkan,
            Self::KEY_LANG1 => Q::Lang1,
            Self::KEY_LANG2 => Q::Lang2,
            Self::KEY_LANG4 => Q::Hiragana,
            Self::KEY_LEFTCONTROL => Q::Ctrl,
            Self::KEY_LEFTSHIFT => Q::Shift,
            Self::KEY_LEFTALT => Q::Alt,
            Self::KEY_LEFT_GUI => Q::MetaL,
            Self::KEY_RIGHTCONTROL => Q::CtrlR,
            Self::KEY_RIGHTSHIFT => Q::ShiftR,
            Self::KEY_RIGHTALT => Q::AltR,
            Self::KEY_RIGHT_GUI => Q::MetaR,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_qemu_name() {
        assert_eq!(serde_json::to_value(QKeyCode::Num1).unwrap(), "1");
        assert_eq!(serde_json::to_value(QKeyCode::ShiftR).unwrap(), "shift_r");
        assert_eq!(serde_json::to_value(QKeyCode::KpEnter).unwrap(), "kp_enter");
        assert_eq!(serde_json::to_value(QKeyCode::AcHome).unwrap(), "ac_home");
    }

    #[test]
    fn maps_hid_keys_to_qcodes() {
        let cases = [
            (KeyboardKey::KEY_A, QKeyCode::A),
            (KeyboardKey::KEY_Z, QKeyCode::Z),
            (KeyboardKey::KEY_1_EXCLAMATION_MARK, QKeyCode::Num1),
            (KeyboardKey::KEY_0_CPARENTHESIS, QKeyCode::Num0),
            (KeyboardKey::KEY_ENTER, QKeyCode::Ret),
            (KeyboardKey::KEY_KEYPAD_ENTER, QKeyCode::KpEnter),
            (KeyboardKey::KEY_SPACEBAR, QKeyCode::Spc),
            (KeyboardKey::KEY_KEYPAD_0_INSERT, QKeyCode::Kp0),
            (KeyboardKey::KEY_PRINTSCREEN, QKeyCode::Print),
            (KeyboardKey::KEY_LEFTCONTROL, QKeyCode::Ctrl),
            (KeyboardKey::KEY_RIGHTALT, QKeyCode::AltR),
            (KeyboardKey::KEY_LEFT_GUI, QKeyCode::MetaL),
            (KeyboardKey::KEY_F24, QKeyCode::F24),
        ];
        for (key, code) in cases {
            assert_eq!(key.as_qmp_qcode(), Some(code), "{key:?}");
        }
    }

    #[test]
    fn keys_without_qcode_are_none() {
        for key in [
            KeyboardKey::KEY_NONE,
            KeyboardKey::KEY_ERRORROLLOVER,
            KeyboardKey::KEY_KEYPAD_HEXADECIMAL,
            KeyboardKey::KEY_CRSEL,
        ] {
            assert_eq!(key.as_qmp_qcode(), None, "{key:?}");
        }
    }
}
