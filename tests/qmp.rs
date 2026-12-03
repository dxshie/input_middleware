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

/// What the mock replies to a command received after negotiation (the command still has
/// its `id`). A reply `"#sleep <ms>"` makes the mock pause instead of sending.
type Responder = fn(&Value) -> Vec<String>;

/// Command 2 (the first after negotiation) gets a late *error*; command 3 gets OK. A client
/// that matches replies by id ignores the late error, one that doesn't would return it.
fn late_error_then_ok(cmd: &Value) -> Vec<String> {
    match cmd["id"].as_u64() {
        Some(2) => vec![
            "#sleep 500".into(),
            r#"{"error": {"class": "GenericError", "desc": "late reply"}}"#.into(),
        ],
        _ => vec![OK.into()],
    }
}

fn reply_ok(_: &Value) -> Vec<String> {
    vec![OK.into()]
}

/// Add `"id"` to a `return`/`error` reply that has none, keeping pretty-printing.
fn with_id(reply: &str, id: Option<&Value>) -> String {
    let (Some(id), Ok(Value::Object(mut msg))) = (id, serde_json::from_str::<Value>(reply)) else {
        return reply.to_string();
    };
    if msg.contains_key("id") || !(msg.contains_key("return") || msg.contains_key("error")) {
        return reply.to_string();
    }
    msg.insert("id".into(), id.clone());
    if reply.contains('\n') {
        serde_json::to_string_pretty(&msg)
            .unwrap()
            .replace('\n', "\r\n")
    } else {
        serde_json::to_string(&msg).unwrap()
    }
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
                let mut cmd: Value = serde_json::from_str(&line).expect("client sent invalid JSON");
                let replies = match (negotiated, cmd["execute"].as_str()) {
                    (false, Some("qmp_capabilities")) => {
                        negotiated = true;
                        vec![OK.into()]
                    }
                    (false, _) => vec![r#"{"error": {"class": "CommandNotFound", "desc": "Expecting capabilities negotiation with 'qmp_capabilities'"}}"#.into()],
                    (true, _) => respond(&cmd),
                };
                // Like QEMU, echo the request id in replies (unless the responder set one).
                let id = cmd.as_object_mut().and_then(|c| c.remove("id"));
                if tx.send(cmd).is_err() {
                    break;
                }
                for reply in replies {
                    if let Some(ms) = reply.strip_prefix("#sleep ") {
                        thread::sleep(Duration::from_millis(ms.parse().unwrap()));
                        continue;
                    }
                    send(&with_id(&reply, id.as_ref()));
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

#[test]
fn late_reply_to_timed_out_command_is_ignored() {
    let mock = MockQmp::start(late_error_then_ok);
    let mut qmp =
        QMPConnection::new(mock.config().set_timeout(Duration::from_millis(300))).unwrap();
    mock.next();

    // Times out; its (error) reply arrives while the next command is in flight.
    assert!(qmp.mouse_move([1, 0]).is_err());
    qmp.mouse_move([2, 0])
        .expect("late error reply must not be taken for this command");
    mock.next();
    mock.next();
}

#[cfg(feature = "tokio")]
mod async_tests {
    use super::*;
    use input_middleware::{
        async_device::{AsyncInputDevice, AsyncInputMiddleware, AsyncInputMiddlewareDeviceAction},
        devices::qmp::AsyncQMPConnection,
    };
    use std::sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    };

    async fn connect(mock: &MockQmp) -> AsyncQMPConnection {
        let conn = AsyncQMPConnection::new(mock.config()).await.unwrap();
        assert_eq!(mock.next(), json!({ "execute": "qmp_capabilities" }));
        conn
    }

    #[tokio::test]
    async fn negotiates_and_sends_events() {
        let mock = MockQmp::start(reply_ok);
        let mut qmp = connect(&mock).await;

        qmp.mouse_move([5, -7]).await.unwrap();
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
        qmp.keyboard_keydown(KeyboardKey::KEY_A).await.unwrap();
        assert_eq!(mock.next_events(), json!([key("a", true)]));
        qmp.mouse_side2_click(ButtonState::Pressed).await.unwrap();
        assert_eq!(mock.next_events(), json!([btn("extra", true)]));
        qmp.mouse_wheel(MwheelState::Down(1)).await.unwrap();
        assert_eq!(
            mock.next_events(),
            json!([btn("wheel-down", true), btn("wheel-down", false)])
        );
    }

    #[tokio::test]
    async fn opens_through_async_input_middleware() {
        let mock = MockQmp::start(reply_ok);
        let mut device = AsyncInputMiddleware::new(InputDevice::QMP(mock.config()))
            .await
            .unwrap();
        assert!(matches!(device, AsyncInputDevice::QMP(_)));
        mock.next();

        // Futures are Send: the device can be driven from a spawned task.
        tokio::spawn(async move { device.mouse_left_click(ButtonState::Pressed).await })
            .await
            .unwrap()
            .unwrap();
        assert_eq!(mock.next_events(), json!([btn("left", true)]));
    }

    #[tokio::test]
    async fn error_reply_is_returned() {
        fn reply_error(_: &Value) -> Vec<String> {
            vec![r#"{"error": {"class": "GenericError", "desc": "No input device"}}"#.into()]
        }
        let mock = MockQmp::start(reply_error);
        let mut qmp = connect(&mock).await;
        let err = qmp.mouse_move([1, 1]).await.unwrap_err();
        assert!(err.to_string().contains("No input device"), "{err}");
    }

    /// On a single-threaded runtime, other tasks keep running while a command waits.
    #[tokio::test(flavor = "current_thread")]
    async fn waiting_for_a_reply_does_not_block_the_runtime() {
        fn slow(_: &Value) -> Vec<String> {
            vec!["#sleep 200".into(), OK.into()]
        }
        let mock = MockQmp::start(slow);
        let mut qmp = connect(&mock).await;

        let ticks = Arc::new(AtomicU32::new(0));
        let ticker = {
            let ticks = ticks.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    ticks.fetch_add(1, Ordering::Relaxed);
                }
            })
        };
        qmp.mouse_move([1, 1]).await.unwrap();
        ticker.abort();
        let ticks = ticks.load(Ordering::Relaxed);
        assert!(
            ticks >= 10,
            "runtime was blocked: only {ticks} ticks in ~200ms"
        );
    }

    #[tokio::test]
    async fn cancelled_call_leaves_connection_usable() {
        let mock = MockQmp::start(late_error_then_ok);
        let mut qmp = connect(&mock).await;

        let cancelled =
            tokio::time::timeout(Duration::from_millis(50), qmp.mouse_move([1, 0])).await;
        assert!(cancelled.is_err(), "call should have been cancelled");
        qmp.mouse_move([2, 0])
            .await
            .expect("late error reply must not be taken for this command");
    }

    #[tokio::test]
    async fn silent_server_times_out() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let _server = thread::spawn(move || listener.accept().map(|(s, _)| s));

        let start = Instant::now();
        let config = QMPConfig::new("127.0.0.1", port).set_timeout(Duration::from_millis(200));
        let err = AsyncQMPConnection::new(config).await.unwrap_err();
        assert_eq!(err.0.kind(), std::io::ErrorKind::TimedOut, "{err:?}");
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
