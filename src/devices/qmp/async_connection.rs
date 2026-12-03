use std::{io, time::Duration};

use log::debug;
use serde_json::Value;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{timeout, Instant},
};

use super::{
    cmd::{mouse::QMPMouseButton, QMPCommand, QMPInputEvent},
    errors::{QMPConnectionError, QMPSendError},
    no_address,
    protocol::{self, Reply},
    QMPConfig,
};
use crate::{
    async_device::AsyncInputMiddlewareDeviceAction,
    button_state::{ButtonState, MwheelState},
    errors::InputMiddlewareSendError,
    keyboardkeys::KeyboardKey,
};

/// A non-blocking QMP session for tokio. See [`QMPConnection`](super::QMPConnection).
///
/// Cancelling a call (dropping its future) is safe while it waits for the reply: commands
/// carry ids and late replies are skipped. If a call is cancelled while its request is
/// still being written, the stream may hold half a request, so later calls fail with
/// `BrokenPipe` and the connection must be reopened.
#[derive(Debug)]
pub struct AsyncQMPConnection {
    stream: TcpStream,
    /// Bytes read but not yet parsed into a message.
    buf: Vec<u8>,
    next_id: u64,
    timeout: Duration,
    write_interrupted: bool,
}

impl AsyncQMPConnection {
    /// Connect to a QMP server and negotiate capabilities.
    pub async fn new(config: QMPConfig) -> Result<Self, QMPConnectionError> {
        let stream = timeout(config.timeout, connect(&config))
            .await
            .map_err(|_| timed_out("connecting to QMP"))??;
        stream.set_nodelay(true)?;
        let mut conn = Self {
            stream,
            buf: Vec::new(),
            next_id: 0,
            timeout: config.timeout,
            write_interrupted: false,
        };
        let deadline = Instant::now() + conn.timeout;
        protocol::check_greeting(&conn.read_message(deadline).await?)?;
        conn.execute(&QMPCommand::QMPCapabilities).await?;
        Ok(conn)
    }

    /// Send a command and wait for its reply, skipping asynchronous events.
    pub async fn execute(&mut self, cmd: &QMPCommand) -> Result<(), QMPSendError> {
        if self.write_interrupted {
            return Err(QMPSendError(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "an earlier QMP request was cancelled mid-write; reconnect",
            )));
        }
        self.next_id += 1;
        let id = self.next_id;
        let line = protocol::request_line(cmd, id)?;
        debug!("QMP send: {}", String::from_utf8_lossy(&line).trim_end());

        let deadline = Instant::now() + self.timeout;
        self.write_interrupted = true;
        tokio::time::timeout_at(deadline, self.stream.write_all(&line))
            .await
            .map_err(|_| timed_out("sending a QMP command"))??;
        self.write_interrupted = false;

        loop {
            let msg = self.read_message(deadline).await?;
            if let Reply::Done(result) = protocol::classify_reply(&msg, id) {
                return Ok(result?);
            }
        }
    }

    /// Inject a batch of input events with `input-send-event`.
    pub async fn send_events(&mut self, events: Vec<QMPInputEvent>) -> Result<(), QMPSendError> {
        self.execute(&QMPCommand::InputSendEvent { events }).await
    }

    /// Read the next complete JSON value. Partial data stays buffered, so cancelling
    /// this does not lose bytes.
    async fn read_message(&mut self, deadline: Instant) -> io::Result<Value> {
        loop {
            if let Some(msg) = self.take_message()? {
                return Ok(msg);
            }
            let mut chunk = [0u8; 4096];
            let n = tokio::time::timeout_at(deadline, self.stream.read(&mut chunk))
                .await
                .map_err(|_| timed_out("waiting for QMP"))??;
            if n == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "QMP connection closed",
                ));
            }
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }

    /// Parse one message off the front of the buffer, if a complete one is there.
    fn take_message(&mut self) -> io::Result<Option<Value>> {
        let mut values = serde_json::Deserializer::from_slice(&self.buf).into_iter::<Value>();
        match values.next() {
            Some(Ok(msg)) => {
                let used = values.byte_offset();
                self.buf.drain(..used);
                Ok(Some(msg))
            }
            Some(Err(e)) if e.is_eof() => Ok(None),
            Some(Err(e)) => Err(e.into()),
            None => {
                // Only whitespace so far.
                self.buf.clear();
                Ok(None)
            }
        }
    }

    async fn button(
        &mut self,
        button: QMPMouseButton,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        Ok(self.send_events(protocol::button(button, state)).await?)
    }

    async fn key(&mut self, key: KeyboardKey, down: bool) -> Result<(), InputMiddlewareSendError> {
        let events = protocol::key(key, down)?;
        Ok(self.send_events(events).await?)
    }
}

async fn connect(config: &QMPConfig) -> io::Result<TcpStream> {
    let mut last_err = None;
    for addr in tokio::net::lookup_host((config.host.as_str(), config.port)).await? {
        match TcpStream::connect(addr).await {
            Ok(stream) => return Ok(stream),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| no_address(config)))
}

fn timed_out(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, format!("timed out {what}"))
}

impl AsyncInputMiddlewareDeviceAction for AsyncQMPConnection {
    async fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        self.key(key, true).await
    }

    async fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        self.key(key, false).await
    }

    async fn mouse_left_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(QMPMouseButton::Left, state).await
    }

    async fn mouse_right_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(QMPMouseButton::Right, state).await
    }

    async fn mouse_middle_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(QMPMouseButton::Middle, state).await
    }

    async fn mouse_side1_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(QMPMouseButton::Side, state).await
    }

    async fn mouse_side2_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(QMPMouseButton::Extra, state).await
    }

    async fn mouse_wheel_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(QMPMouseButton::Middle, state).await
    }

    async fn mouse_wheel(&mut self, state: MwheelState) -> Result<(), InputMiddlewareSendError> {
        match protocol::wheel(state) {
            Some(events) => Ok(self.send_events(events).await?),
            None => Ok(()),
        }
    }

    async fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError> {
        Ok(self.send_events(protocol::mouse_move(pos)).await?)
    }
}
