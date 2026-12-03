//! QEMU Machine Protocol (QMP) input device.
//!
//! Start the guest with a TCP QMP socket, e.g.
//! `qemu-system-x86_64 ... -qmp tcp:127.0.0.1:4444,server=on,wait=off`,
//! and connect with [`QMPConnection::new`].

pub mod cmd;
pub mod errors;

use std::{
    io::{self, BufReader, Write},
    net::{TcpStream, ToSocketAddrs},
    time::Duration,
};

use cmd::{
    mouse::{QMPAxis, QMPMouseButton},
    QMPCommand, QMPInputEvent,
};
use errors::{QMPConnectionError, QMPSendError};
use log::debug;
use serde::Deserialize;
use serde_json::Value;

use crate::{
    button_state::{ButtonState, MwheelState},
    errors::InputMiddlewareSendError,
    keyboardkeys::KeyboardKey,
    InputMiddlewareDeviceAction,
};

#[derive(Debug, Clone)]
pub struct QMPConfig {
    pub host: String,
    pub port: u16,
    /// Timeout for connecting and for each command's reply. Default is 3 seconds.
    pub timeout: Duration,
}

impl Default for QMPConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 4444,
            timeout: Duration::from_secs(3),
        }
    }
}

impl QMPConfig {
    pub fn new(host: &str, port: u16) -> Self {
        Self {
            host: host.into(),
            port,
            ..Default::default()
        }
    }

    pub fn set_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

/// A QMP session that has completed capabilities negotiation.
///
/// Every command waits for QEMU's reply, so errors reported by QEMU
/// (e.g. no input device attached) are returned to the caller.
pub struct QMPConnection {
    writer: TcpStream,
    reader: BufReader<TcpStream>,
}

impl QMPConnection {
    /// Connect to a QMP server and negotiate capabilities.
    pub fn new(config: QMPConfig) -> Result<QMPConnection, QMPConnectionError> {
        let stream = connect(&config)?;
        // Commands are tiny request/response pairs; Nagle would add latency to every one.
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(config.timeout))?;
        stream.set_write_timeout(Some(config.timeout))?;
        let reader = BufReader::new(stream.try_clone()?);
        let mut conn = Self {
            writer: stream,
            reader,
        };

        let greeting = conn.read_message()?;
        if greeting.get("QMP").is_none() {
            return Err(QMPConnectionError(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("expected QMP greeting, got: {greeting}"),
            )));
        }
        debug!("QMP greeting: {greeting}");
        conn.execute(&QMPCommand::QMPCapabilities)?;
        Ok(conn)
    }

    /// Send a command and wait for its reply, skipping any asynchronous events.
    pub fn execute(&mut self, cmd: &QMPCommand) -> Result<(), QMPSendError> {
        let mut buf = serde_json::to_vec(cmd).map_err(io::Error::from)?;
        buf.push(b'\n');
        debug!("QMP send: {}", String::from_utf8_lossy(&buf).trim_end());
        self.writer.write_all(&buf)?;
        self.writer.flush()?;

        loop {
            let msg = self.read_message()?;
            if msg.get("return").is_some() {
                return Ok(());
            }
            if let Some(err) = msg.get("error") {
                let class = err
                    .get("class")
                    .and_then(Value::as_str)
                    .unwrap_or("Unknown");
                let desc = err.get("desc").and_then(Value::as_str).unwrap_or("");
                return Err(QMPSendError(io::Error::other(format!(
                    "QMP error {class}: {desc}"
                ))));
            }
            if msg.get("event").is_some() {
                debug!("QMP event ignored: {msg}");
                continue;
            }
            return Err(QMPSendError(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unexpected QMP message: {msg}"),
            )));
        }
    }

    /// Inject a batch of input events with `input-send-event`.
    pub fn send_events(&mut self, events: Vec<QMPInputEvent>) -> Result<(), QMPSendError> {
        self.execute(&QMPCommand::InputSendEvent { events })
    }

    fn read_message(&mut self) -> io::Result<Value> {
        // Parse one JSON value straight off the stream so pretty-printed replies work too.
        let mut de = serde_json::Deserializer::from_reader(&mut self.reader);
        Ok(Value::deserialize(&mut de)?)
    }

    fn button(&mut self, button: QMPMouseButton, state: ButtonState) -> Result<(), QMPSendError> {
        let down = matches!(state, ButtonState::Pressed);
        self.send_events(vec![QMPInputEvent::button(button, down)])
    }

    fn key(&mut self, key: KeyboardKey, down: bool) -> Result<(), QMPSendError> {
        let code = key.as_qmp_qcode().ok_or_else(|| {
            QMPSendError(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("{key:?} has no QEMU key code"),
            ))
        })?;
        self.send_events(vec![QMPInputEvent::key(code, down)])
    }
}

fn connect(config: &QMPConfig) -> io::Result<TcpStream> {
    let mut last_err = None;
    for addr in (config.host.as_str(), config.port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, config.timeout) {
            Ok(stream) => return Ok(stream),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "{}:{} did not resolve to any address",
                config.host, config.port
            ),
        )
    }))
}

impl InputMiddlewareDeviceAction for QMPConnection {
    fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        Ok(self.key(key, true)?)
    }

    fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        Ok(self.key(key, false)?)
    }

    fn mouse_left_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.button(QMPMouseButton::Left, state)?)
    }

    fn mouse_right_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.button(QMPMouseButton::Right, state)?)
    }

    fn mouse_middle_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.button(QMPMouseButton::Middle, state)?)
    }

    fn mouse_side1_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.button(QMPMouseButton::Side, state)?)
    }

    fn mouse_side2_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.button(QMPMouseButton::Extra, state)?)
    }

    fn mouse_wheel_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.button(QMPMouseButton::Middle, state)?)
    }

    /// Each unit is one wheel notch. QEMU models a notch as a press of the
    /// `wheel-up`/`wheel-down` button, so `n` notches are sent as `n` press/release
    /// pairs in a single batch. [`MwheelState::Released`] sends nothing.
    fn mouse_wheel(&mut self, state: MwheelState) -> Result<(), InputMiddlewareSendError> {
        let amount: i32 = state.into();
        let button = match amount {
            0 => return Ok(()),
            1.. => QMPMouseButton::WheelUp,
            _ => QMPMouseButton::WheelDown,
        };
        let events = (0..amount.unsigned_abs())
            .flat_map(|_| {
                [
                    QMPInputEvent::button(button, true),
                    QMPInputEvent::button(button, false),
                ]
            })
            .collect();
        Ok(self.send_events(events)?)
    }

    fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError> {
        Ok(self.send_events(vec![
            QMPInputEvent::rel(QMPAxis::X, pos[0]),
            QMPInputEvent::rel(QMPAxis::Y, pos[1]),
        ])?)
    }
}
