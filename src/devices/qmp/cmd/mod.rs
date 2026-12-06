//! Wire types for the subset of the QEMU Machine Protocol used by this crate.
//!
//! See <https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html> (`input-send-event`).

pub mod key;
pub mod mouse;

use key::QKeyCode;
use mouse::{QMPAxis, QMPMouseButton};
use serde::Serialize;

/// A command sent to the QMP server.
///
/// Serializes to `{"execute": "<name>", "arguments": {...}}`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "execute", content = "arguments")]
pub enum QMPCommand {
    /// Leaves capabilities negotiation mode. Must be the first command after the greeting.
    #[serde(rename = "qmp_capabilities")]
    QMPCapabilities,
    /// Injects input events into the guest. All events in one command are delivered
    /// to the guest as one batch.
    #[serde(rename = "input-send-event")]
    InputSendEvent { events: Vec<QMPInputEvent> },
}

/// A single `InputEvent` as defined by the QMP schema.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
pub enum QMPInputEvent {
    Key { down: bool, key: QMPKeyValue },
    Btn { down: bool, button: QMPMouseButton },
    Rel { axis: QMPAxis, value: i64 },
    Abs { axis: QMPAxis, value: i64 },
}

/// A `KeyValue` as defined by the QMP schema.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
pub enum QMPKeyValue {
    /// Raw scancode.
    Number(i64),
    /// QEMU key code.
    Qcode(QKeyCode),
}

impl QMPInputEvent {
    pub fn key(code: QKeyCode, down: bool) -> Self {
        Self::Key {
            down,
            key: QMPKeyValue::Qcode(code),
        }
    }

    pub fn button(button: QMPMouseButton, down: bool) -> Self {
        Self::Btn { down, button }
    }

    pub fn rel(axis: QMPAxis, value: i32) -> Self {
        Self::Rel {
            axis,
            value: value.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn capabilities_has_no_arguments() {
        assert_eq!(
            serde_json::to_value(QMPCommand::QMPCapabilities).unwrap(),
            json!({ "execute": "qmp_capabilities" })
        );
    }

    #[test]
    fn input_send_event_matches_qmp_schema() {
        let cmd = QMPCommand::InputSendEvent {
            events: vec![
                QMPInputEvent::rel(QMPAxis::X, 10),
                QMPInputEvent::button(QMPMouseButton::WheelUp, true),
                QMPInputEvent::key(QKeyCode::Ctrl, false),
                QMPInputEvent::Key {
                    down: true,
                    key: QMPKeyValue::Number(0x1d),
                },
            ],
        };
        assert_eq!(
            serde_json::to_value(cmd).unwrap(),
            json!({
                "execute": "input-send-event",
                "arguments": { "events": [
                    { "type": "rel", "data": { "axis": "x", "value": 10 } },
                    { "type": "btn", "data": { "down": true, "button": "wheel-up" } },
                    { "type": "key", "data": { "down": false, "key": { "type": "qcode", "data": "ctrl" } } },
                    { "type": "key", "data": { "down": true, "key": { "type": "number", "data": 29 } } },
                ] }
            })
        );
    }
}
