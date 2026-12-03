#![cfg(feature = "qmp")]

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use input_middleware::{
    button_state::{ButtonState, MwheelState},
    devices::qmp::{QMPConfig, QMPConnection},
    keyboardkeys::KeyboardKey,
    InputDevice, InputMiddleware, InputMiddlewareDeviceAction,
};
use serde_json::{json, Value};

const GREETING: &str = r#"{"QMP": {"version": {"qemu": {"micro": 0, "minor": 2, "major": 9}, "package": ""}, "capabilities": ["oob"]}}"#;
const OK: &str = r#"{"return": {}}"#;

/// What the mock replies to a command received after negotiation.
type Responder = fn(&Value) -> Vec<String>;

fn reply_ok(_: &Value) -> Vec<String> {
    vec![OK.into()]
}

/// A minimal QMP server: sends the greeting, enforces `qmp_capabilities` first like QEMU,
/// then answers each command via `respond`. Every received command is forwarded on the channel.
struct MockQmp {
    port: u16,
    received: Receiver<Value>,
}

impl MockQmp {
    fn start(respond: Responder) -> Self {
        Self::start_with_greeting(GREETING, respond)
    }

    fn start_with_greeting(greeting: &'static str, respond: Responder) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, received) = mpsc::channel();
        thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut writer = stream.try_clone().unwrap();
            let mut send = |line: &str| {
                // QEMU terminates each message with CRLF.
                let _ = writer.write_all(format!("{line}\r\n").as_bytes());
            };
            send(greeting);
            let mut negotiated = false;
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                let cmd: Value = serde_json::from_str(&line).expect("client sent invalid JSON");
                let replies = match (negotiated, cmd["execute"].as_str()) {
                    (false, Some("qmp_capabilities")) => {
                        negotiated = true;
                        vec![OK.into()]
                    }
                    (false, _) => vec![r#"{"error": {"class": "CommandNotFound", "desc": "Expecting capabilities negotiation with 'qmp_capabilities'"}}"#.into()],
                    (true, _) => respond(&cmd),
                };
                if tx.send(cmd).is_err() {
                    break;
                }
                for reply in replies {
                    send(&reply);
                }
            }
        });
        Self { port, received }
    }

    fn config(&self) -> QMPConfig {
        QMPConfig::new("127.0.0.1", self.port).set_timeout(Duration::from_secs(2))
    }

    fn connect(&self) -> QMPConnection {
        let conn = QMPConnection::new(self.config()).expect("QMP connection");
        assert_eq!(self.next(), json!({ "execute": "qmp_capabilities" }));
        conn
    }

    fn next(&self) -> Value {
        self.received
            .recv_timeout(Duration::from_secs(2))
            .expect("mock received no command")
    }

    /// The events of the next `input-send-event` command.
    fn next_events(&self) -> Value {
        let cmd = self.next();
        assert_eq!(cmd["execute"], "input-send-event", "{cmd}");
        cmd["arguments"]["events"].clone()
    }
}

fn btn(button: &str, down: bool) -> Value {
    json!({ "type": "btn", "data": { "down": down, "button": button } })
}

fn key(qcode: &str, down: bool) -> Value {
    json!({ "type": "key", "data": { "down": down, "key": { "type": "qcode", "data": qcode } } })
}

#[test]
fn negotiates_capabilities_on_connect() {
    let mock = MockQmp::start(reply_ok);
    mock.connect();
}

#[test]
fn mouse_move_sends_relative_axes() {
    let mock = MockQmp::start(reply_ok);
    let mut qmp = mock.connect();

    qmp.mouse_move([5, -7]).unwrap();

    assert_eq!(
        mock.next(),
        json!({
            "execute": "input-send-event",
            "arguments": { "events": [
                { "type": "rel", "data": { "axis": "x", "value": 5 } },
                { "type": "rel", "data": { "axis": "y", "value": -7 } },
            ] }
        })
    );
}

#[test]
fn mouse_buttons_map_to_qmp_buttons() {
    type Click = fn(
        &mut QMPConnection,
        ButtonState,
    ) -> Result<(), input_middleware::errors::InputMiddlewareSendError>;
    let cases: [(Click, &str); 6] = [
        (QMPConnection::mouse_left_click, "left"),
        (QMPConnection::mouse_right_click, "right"),
        (QMPConnection::mouse_middle_click, "middle"),
        (QMPConnection::mouse_wheel_click, "middle"),
        (QMPConnection::mouse_side1_click, "side"),
        (QMPConnection::mouse_side2_click, "extra"),
    ];

    let mock = MockQmp::start(reply_ok);
    let mut qmp = mock.connect();
    for (click, name) in cases {
        click(&mut qmp, ButtonState::Pressed).unwrap();
        assert_eq!(mock.next_events(), json!([btn(name, true)]), "{name} press");
        click(&mut qmp, ButtonState::Released).unwrap();
        assert_eq!(
            mock.next_events(),
            json!([btn(name, false)]),
            "{name} release"
        );
    }
}

#[test]
fn mouse_wheel_sends_one_press_release_pair_per_notch() {
    let mock = MockQmp::start(reply_ok);
    let mut qmp = mock.connect();

    qmp.mouse_wheel(MwheelState::Up(2)).unwrap();
    assert_eq!(
        mock.next_events(),
        json!([
            btn("wheel-up", true),
            btn("wheel-up", false),
            btn("wheel-up", true),
            btn("wheel-up", false),
        ])
    );

    qmp.mouse_wheel(MwheelState::Down(1)).unwrap();
    assert_eq!(
        mock.next_events(),
        json!([btn("wheel-down", true), btn("wheel-down", false)])
    );

    // Released is a no-op: the next command the mock sees is the mouse move.
    qmp.mouse_wheel(MwheelState::Released).unwrap();
    qmp.mouse_move([1, 0]).unwrap();
    assert_eq!(mock.next_events()[0]["type"], "rel");
}

#[test]
fn keyboard_sends_qcodes() {
    let mock = MockQmp::start(reply_ok);
    let mut qmp = mock.connect();

    qmp.keyboard_keydown(KeyboardKey::KEY_LEFTCONTROL).unwrap();
    assert_eq!(mock.next_events(), json!([key("ctrl", true)]));
    qmp.keyboard_keydown(KeyboardKey::KEY_A).unwrap();
    assert_eq!(mock.next_events(), json!([key("a", true)]));
    qmp.keyboard_keyup(KeyboardKey::KEY_A).unwrap();
    assert_eq!(mock.next_events(), json!([key("a", false)]));
    qmp.keyboard_keyup(KeyboardKey::KEY_LEFTCONTROL).unwrap();
    assert_eq!(mock.next_events(), json!([key("ctrl", false)]));
}

#[test]
fn unmapped_key_is_rejected_without_sending() {
    let mock = MockQmp::start(reply_ok);
    let mut qmp = mock.connect();

    let err = qmp.keyboard_keydown(KeyboardKey::KEY_NONE).unwrap_err();
    assert_eq!(err.0.kind(), std::io::ErrorKind::Unsupported);

    qmp.keyboard_keydown(KeyboardKey::KEY_B).unwrap();
    assert_eq!(mock.next_events(), json!([key("b", true)]));
}

#[test]
fn qmp_error_reply_is_returned() {
    fn reply_error(_: &Value) -> Vec<String> {
        vec![r#"{"error": {"class": "GenericError", "desc": "No input device"}}"#.into()]
    }
    let mock = MockQmp::start(reply_error);
    let mut qmp = mock.connect();

    let err = qmp.mouse_move([1, 1]).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("GenericError") && msg.contains("No input device"),
        "{msg}"
    );
}

#[test]
fn async_events_before_reply_are_skipped() {
    fn reply_with_event(_: &Value) -> Vec<String> {
        vec![
            r#"{"event": "RESUME", "timestamp": {"seconds": 1, "microseconds": 2}}"#.into(),
            OK.into(),
        ]
    }
    let mock = MockQmp::start(reply_with_event);
    let mut qmp = mock.connect();

    qmp.mouse_move([1, 1]).unwrap();
    qmp.mouse_move([2, 2]).unwrap();
    mock.next();
    mock.next();
}

#[test]
fn pretty_printed_replies_are_accepted() {
    fn reply_pretty(_: &Value) -> Vec<String> {
        vec!["{\r\n    \"return\": {\r\n    }\r\n}".into()]
    }
    let mock = MockQmp::start(reply_pretty);
    let mut qmp = mock.connect();
    qmp.mouse_move([1, 1]).unwrap();
    qmp.mouse_move([1, 1]).unwrap();
}

#[test]
fn missing_greeting_fails_to_connect() {
    let mock = MockQmp::start_with_greeting(r#"{"hello": "not qmp"}"#, reply_ok);
    let err = QMPConnection::new(mock.config())
        .err()
        .expect("connect should fail");
    assert_eq!(err.0.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn silent_server_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // Accept but never send the greeting.
    let server = thread::spawn(move || listener.accept().map(|(s, _)| s));

    let start = Instant::now();
    let result = QMPConnection::new(
        QMPConfig::new("127.0.0.1", port).set_timeout(Duration::from_millis(200)),
    );
    let err = result.err().expect("connect should time out");
    assert!(
        matches!(
            err.0.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ),
        "{err:?}"
    );
    assert!(start.elapsed() < Duration::from_secs(2));
    drop(server.join());
}

#[test]
fn connection_refused_is_an_error() {
    // Bind then drop to get a port that is very likely closed.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    assert!(QMPConnection::new(QMPConfig::new("127.0.0.1", port)).is_err());
}

#[test]
fn closed_connection_is_a_send_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        writeln!(stream, "{GREETING}").unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        writeln!(stream, "{OK}").unwrap();
        // Close right after negotiation.
        stream.shutdown(std::net::Shutdown::Both).unwrap();
    });

    let mut qmp = QMPConnection::new(QMPConfig::new("127.0.0.1", port)).unwrap();
    // Wait for the server to close so the send deterministically fails.
    thread::sleep(Duration::from_millis(50));
    assert!(qmp.mouse_move([1, 1]).is_err());
}

#[test]
fn works_through_input_middleware() {
    fn assert_send_sync<T: Send + Sync + ?Sized>(_: &T) {}

    let mock = MockQmp::start(reply_ok);
    let mut device = InputMiddleware::new(InputDevice::QMP(mock.config())).unwrap();
    assert_send_sync(&device);
    assert_eq!(mock.next(), json!({ "execute": "qmp_capabilities" }));

    device.mouse_move([3, 4]).unwrap();
    assert_eq!(mock.next_events()[1]["data"]["value"], 4);

    // The connection can be moved to another thread.
    thread::spawn(move || device.mouse_left_click(ButtonState::Pressed).unwrap())
        .join()
        .unwrap();
    assert_eq!(mock.next_events(), json!([btn("left", true)]));
}
