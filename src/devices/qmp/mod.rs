//! QEMU Machine Protocol (QMP) input device.
//!
//! Start the guest with a TCP QMP socket, e.g.
//! `qemu-system-x86_64 ... -qmp tcp:127.0.0.1:4444,server=on,wait=off`,
//! and connect with [`QMPConnection::new`] (blocking) or, with the `tokio` feature,
//! [`AsyncQMPConnection::new`].

#[cfg(feature = "tokio")]
mod async_connection;
pub mod cmd;
pub mod errors;
mod protocol;

use std::{
    io::{self, BufReader, Write},
    net::{TcpStream, ToSocketAddrs},
    time::Duration,
};

#[cfg(feature = "tokio")]
pub use async_connection::AsyncQMPConnection;
use cmd::{mouse::QMPMouseButton, QMPCommand, QMPInputEvent};
use errors::{QMPConnectionError, QMPSendError};
use log::debug;
use protocol::Reply;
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
/// (e.g. no input device attached) are returned to the caller. Commands carry an id,
/// so a reply that arrives after its command timed out is not mistaken for the next one.
pub struct QMPConnection {
    writer: TcpStream,
    reader: BufReader<TcpStream>,
    next_id: u64,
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
            next_id: 0,
        };
        protocol::check_greeting(&conn.read_message()?)?;
        conn.execute(&QMPCommand::QMPCapabilities)?;
        Ok(conn)
    }

    /// Send a command and wait for its reply, skipping asynchronous events.
    pub fn execute(&mut self, cmd: &QMPCommand) -> Result<(), QMPSendError> {
        self.next_id += 1;
        let id = self.next_id;
        let line = protocol::request_line(cmd, id)?;
        debug!("QMP send: {}", String::from_utf8_lossy(&line).trim_end());
        self.writer.write_all(&line)?;
        self.writer.flush()?;
        loop {
            if let Reply::Done(result) = protocol::classify_reply(&self.read_message()?, id) {
                return Ok(result?);
            }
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
        self.send_events(protocol::button(button, state))
    }

    fn key(&mut self, key: KeyboardKey, down: bool) -> Result<(), QMPSendError> {
        self.send_events(protocol::key(key, down)?)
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
    Err(last_err.unwrap_or_else(|| no_address(config)))
}

pub(crate) fn no_address(config: &QMPConfig) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!(
            "{}:{} did not resolve to any address",
            config.host, config.port
        ),
    )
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

    /// [`MwheelState::Released`] sends nothing.
    fn mouse_wheel(&mut self, state: MwheelState) -> Result<(), InputMiddlewareSendError> {
        match protocol::wheel(state) {
            Some(events) => Ok(self.send_events(events)?),
            None => Ok(()),
        }
    }

    fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError> {
        Ok(self.send_events(protocol::mouse_move(pos))?)
    }
}
