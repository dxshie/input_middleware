use serde::Serialize;

/// `InputAxis` from the QMP schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum QMPAxis {
    X,
    Y,
}

/// `InputButton` from the QMP schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum QMPMouseButton {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
    /// Back / side button (often "mouse 4").
    Side,
    /// Forward / extra button (often "mouse 5").
    Extra,
    WheelLeft,
    WheelRight,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_qmp_schema() {
        let cases = [
            (QMPMouseButton::Left, "left"),
            (QMPMouseButton::Middle, "middle"),
            (QMPMouseButton::Right, "right"),
            (QMPMouseButton::WheelUp, "wheel-up"),
            (QMPMouseButton::WheelDown, "wheel-down"),
            (QMPMouseButton::Side, "side"),
            (QMPMouseButton::Extra, "extra"),
            (QMPMouseButton::WheelLeft, "wheel-left"),
            (QMPMouseButton::WheelRight, "wheel-right"),
        ];
        for (button, name) in cases {
            assert_eq!(serde_json::to_value(button).unwrap(), name);
        }
        assert_eq!(serde_json::to_value(QMPAxis::X).unwrap(), "x");
        assert_eq!(serde_json::to_value(QMPAxis::Y).unwrap(), "y");
    }
}
