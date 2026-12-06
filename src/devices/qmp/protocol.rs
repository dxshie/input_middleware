//! I/O-free QMP logic shared by the blocking and async connections.

use std::io;

use log::debug;
use serde_json::Value;

use super::cmd::{
    mouse::{QMPAxis, QMPMouseButton},
    QMPCommand, QMPInputEvent,
};
use crate::{
    button_state::{ButtonState, MwheelState},
    keyboardkeys::KeyboardKey,
};

/// Serialize a command as one line, tagged with `id`. QEMU echoes the id in its reply,
/// which lets a late reply to an abandoned command be told apart from the current one.
pub(crate) fn request_line(cmd: &QMPCommand, id: u64) -> io::Result<Vec<u8>> {
    let mut value = serde_json::to_value(cmd).map_err(io::Error::from)?;
    if let Value::Object(map) = &mut value {
        map.insert("id".into(), id.into());
    }
    let mut line = serde_json::to_vec(&value).map_err(io::Error::from)?;
    line.push(b'\n');
    Ok(line)
}

pub(crate) fn check_greeting(msg: &Value) -> io::Result<()> {
    if msg.get("QMP").is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("expected QMP greeting, got: {msg}"),
        ));
    }
    debug!("QMP greeting: {msg}");
    Ok(())
}

pub(crate) enum Reply {
    /// The reply to the command with this id.
    Done(io::Result<()>),
    /// An asynchronous event, or a late reply to an earlier command.
    Ignore,
}

pub(crate) fn classify_reply(msg: &Value, id: u64) -> Reply {
    if msg.get("event").is_some() {
        debug!("QMP event ignored: {msg}");
        return Reply::Ignore;
    }
    match msg.get("id") {
        Some(got) if got.as_u64() != Some(id) => {
            debug!("QMP reply for an earlier command ignored: {msg}");
            return Reply::Ignore;
        }
        _ => {}
    }
    if msg.get("return").is_some() {
        return Reply::Done(Ok(()));
    }
    if let Some(err) = msg.get("error") {
        let class = err
            .get("class")
            .and_then(Value::as_str)
            .unwrap_or("Unknown");
        let desc = err.get("desc").and_then(Value::as_str).unwrap_or("");
        return Reply::Done(Err(io::Error::other(format!("QMP error {class}: {desc}"))));
    }
    Reply::Done(Err(io::Error::new(
        io::ErrorKind::InvalidData,
        format!("unexpected QMP message: {msg}"),
    )))
}

pub(crate) fn mouse_move(pos: [i32; 2]) -> Vec<QMPInputEvent> {
    vec![
        QMPInputEvent::rel(QMPAxis::X, pos[0]),
        QMPInputEvent::rel(QMPAxis::Y, pos[1]),
    ]
}

pub(crate) fn button(button: QMPMouseButton, state: ButtonState) -> Vec<QMPInputEvent> {
    vec![QMPInputEvent::button(
        button,
        matches!(state, ButtonState::Pressed),
    )]
}

/// Each unit is one wheel notch. QEMU models a notch as a press of the
/// `wheel-up`/`wheel-down` button, so `n` notches are `n` press/release pairs in one batch.
/// `None` when there is nothing to send.
pub(crate) fn wheel(state: MwheelState) -> Option<Vec<QMPInputEvent>> {
    let amount: i32 = state.into();
    let button = match amount {
        0 => return None,
        1.. => QMPMouseButton::WheelUp,
        _ => QMPMouseButton::WheelDown,
    };
    Some(
        (0..amount.unsigned_abs())
            .flat_map(|_| {
                [
                    QMPInputEvent::button(button, true),
                    QMPInputEvent::button(button, false),
                ]
            })
            .collect(),
    )
}

pub(crate) fn key(key: KeyboardKey, down: bool) -> io::Result<Vec<QMPInputEvent>> {
    let code = key.as_qmp_qcode().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::Unsupported,
            format!("{key:?} has no QEMU key code"),
        )
    })?;
    Ok(vec![QMPInputEvent::key(code, down)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn request_carries_id() {
        let line = request_line(&QMPCommand::QMPCapabilities, 7).unwrap();
        assert_eq!(line.last(), Some(&b'\n'));
        let value: Value = serde_json::from_slice(&line).unwrap();
        assert_eq!(value, json!({ "execute": "qmp_capabilities", "id": 7 }));
    }

    #[test]
    fn replies_are_matched_by_id() {
        let done_ok = |r| matches!(r, Reply::Done(Ok(())));
        assert!(done_ok(classify_reply(
            &json!({ "return": {}, "id": 3 }),
            3
        )));
        assert!(done_ok(classify_reply(&json!({ "return": {} }), 3)));
        assert!(matches!(
            classify_reply(&json!({ "return": {}, "id": 2 }), 3),
            Reply::Ignore
        ));
        assert!(matches!(
            classify_reply(&json!({ "event": "RESUME" }), 3),
            Reply::Ignore
        ));
        let Reply::Done(Err(e)) = classify_reply(
            &json!({ "error": { "class": "GenericError", "desc": "nope" }, "id": 3 }),
            3,
        ) else {
            panic!("expected error");
        };
        assert_eq!(e.to_string(), "QMP error GenericError: nope");
    }
}
