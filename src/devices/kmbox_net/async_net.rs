use std::{io, net::Ipv4Addr, time::Duration};

use log::{debug, info};
use tokio::{net::UdpSocket, time::Instant};

use super::{
    errors::{KMBoxNetConnectionError, KMBoxNetSendError},
    monitor::MonitorReport,
    session::{self, MouseButton, Packet, ReplyCheck, Session},
    KMBoxNetConfig, TraceCurve, TRACE_MAX_STEPS,
};
use crate::{
    async_device::AsyncInputMiddlewareDeviceAction,
    button_state::{ButtonState, MwheelState},
    errors::InputMiddlewareSendError,
    keyboardkeys::KeyboardKey,
};

/// A non-blocking connection to a KMBox Net for tokio. See [`KMBoxNet`](super::KMBoxNet)
/// for behaviour; the methods are the same, as `async fn`s.
///
/// Cancelling a call (dropping its future) is safe: a reply that arrives later is
/// recognised by its sequence number and skipped by the next call. The held-button and
/// held-key state is updated before sending, as with the blocking connection.
#[derive(Debug)]
pub struct AsyncKMBoxNet {
    socket: UdpSocket,
    session: Session,
    timeout: Duration,
}

impl AsyncKMBoxNet {
    pub async fn new(config: KMBoxNetConfig) -> Result<Self, KMBoxNetConnectionError> {
        let mac = session::parse_uuid(&config)?;
        let addr = tokio::net::lookup_host((config.ip.as_str(), config.port))
            .await?
            .next()
            .ok_or_else(|| session::no_address(&config))?;
        let socket = UdpSocket::bind(session::unspecified_for(addr)).await?;
        socket.connect(addr).await?;

        let km = Self {
            socket,
            session: Session::new(mac),
            timeout: config.timeout,
        };
        km.transact(&km.session.connect())
            .await
            .map_err(|e| session::connect_error(e, addr))?;
        info!("KMBox Net connected at {addr}");
        Ok(km)
    }

    /// Set how long to wait for the box to acknowledge a command.
    pub fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }

    /// Move relative to the current position, letting the box spread the movement over
    /// roughly `duration`.
    pub async fn mouse_move_auto(
        &mut self,
        position: [i32; 2],
        duration: Duration,
    ) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.mouse_move_auto(position, duration);
        self.send(packet).await
    }

    /// Move relative to the current position along a Bezier curve, taking roughly `duration`.
    pub async fn mouse_move_bezier(
        &mut self,
        position: [i32; 2],
        duration: Duration,
        control1: [i32; 2],
        control2: [i32; 2],
    ) -> Result<(), KMBoxNetSendError> {
        let packet = self
            .session
            .mouse_move_bezier(position, duration, control1, control2);
        self.send(packet).await
    }

    /// See [`KMBoxNet::trace`](super::KMBoxNet::trace).
    pub async fn trace(&mut self, curve: TraceCurve, steps: u8) -> Result<(), KMBoxNetSendError> {
        let packet = self
            .session
            .trace(curve as u8, steps.clamp(1, TRACE_MAX_STEPS));
        self.send(packet).await
    }

    /// See [`KMBoxNet::trace_off`](super::KMBoxNet::trace_off).
    pub async fn trace_off(&mut self) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.trace(TraceCurve::Bezier as u8, 0);
        self.send(packet).await
    }

    /// See [`KMBoxNet::mask_mouse`](super::KMBoxNet::mask_mouse).
    pub async fn mask_mouse(&mut self, mask: u8) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.mask_mouse(mask);
        self.send(packet).await
    }

    pub async fn mask_keyboard_key(&mut self, key: KeyboardKey) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.mask_keyboard_key(key)?;
        self.send(packet).await
    }

    pub async fn unmask_keyboard_key(&mut self, key: KeyboardKey) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.unmask_keyboard_key(key)?;
        self.send(packet).await
    }

    pub async fn unmask_all(&mut self) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.unmask_all();
        self.send(packet).await
    }

    /// Ask the box to send its physical input to UDP `port` on this machine.
    pub async fn monitor(
        &mut self,
        port: u16,
    ) -> Result<AsyncKMBoxNetMonitor, KMBoxNetConnectionError> {
        let packet = self.session.monitor(port)?;
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
        self.send(packet).await?;
        debug!("KMBox Net monitor enabled on port {port}");
        Ok(AsyncKMBoxNetMonitor { socket })
    }

    pub async fn stop_monitor(&mut self) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.stop_monitor();
        self.send(packet).await
    }

    /// Reboot the box. The connection is unusable afterwards.
    pub async fn reboot(mut self) -> Result<(), KMBoxNetSendError> {
        let packet = self.session.reboot();
        self.send(packet).await
    }

    async fn button(
        &mut self,
        button: MouseButton,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        let packet = self.session.button(button, state);
        Ok(self.send(packet).await?)
    }

    async fn send(&self, packet: Packet) -> Result<(), KMBoxNetSendError> {
        Ok(self.transact(&packet).await?)
    }

    /// Send one packet and wait for the box's reply to it.
    async fn transact(&self, packet: &Packet) -> io::Result<()> {
        let deadline = Instant::now() + self.timeout;
        let timed_out = |_| io::Error::new(io::ErrorKind::TimedOut, "no reply from KMBox Net");
        tokio::time::timeout_at(deadline, self.socket.send(packet.bytes()))
            .await
            .map_err(timed_out)??;
        let mut reply = [0u8; 1024];
        loop {
            let n = tokio::time::timeout_at(deadline, self.socket.recv(&mut reply))
                .await
                .map_err(timed_out)??;
            if let ReplyCheck::Accept = session::check_reply(&packet.head, &reply[..n]) {
                return Ok(());
            }
        }
    }
}

/// Receives the box's physical input without blocking. See
/// [`KMBoxNetMonitor`](super::KMBoxNetMonitor).
#[derive(Debug)]
pub struct AsyncKMBoxNetMonitor {
    socket: UdpSocket,
}

impl AsyncKMBoxNetMonitor {
    /// Wait for the next report. Wrap in `tokio::time::timeout` to bound the wait.
    pub async fn recv(&self) -> io::Result<MonitorReport> {
        let mut buf = [0u8; 1024];
        loop {
            let n = self.socket.recv(&mut buf).await?;
            match MonitorReport::parse(&buf[..n]) {
                Some(report) => return Ok(report),
                None => debug!("ignoring {n}-byte datagram on the monitor socket"),
            }
        }
    }

    pub fn local_addr(&self) -> io::Result<std::net::SocketAddr> {
        self.socket.local_addr()
    }
}

impl AsyncInputMiddlewareDeviceAction for AsyncKMBoxNet {
    async fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        let packet = self.session.key_down(key)?;
        Ok(self.send(packet).await?)
    }

    async fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        let packet = self.session.key_up(key)?;
        Ok(self.send(packet).await?)
    }

    async fn mouse_left_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(MouseButton::Left, state).await
    }

    async fn mouse_right_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(MouseButton::Right, state).await
    }

    async fn mouse_middle_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(MouseButton::Middle, state).await
    }

    async fn mouse_side1_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(MouseButton::Side1, state).await
    }

    async fn mouse_side2_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(MouseButton::Side2, state).await
    }

    async fn mouse_wheel_click(
        &mut self,
        state: ButtonState,
    ) -> Result<(), InputMiddlewareSendError> {
        self.button(MouseButton::Middle, state).await
    }

    async fn mouse_wheel(&mut self, state: MwheelState) -> Result<(), InputMiddlewareSendError> {
        let packet = self.session.wheel(state.into());
        Ok(self.send(packet).await?)
    }

    async fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError> {
        let packet = self.session.mouse_move(pos);
        Ok(self.send(packet).await?)
    }
}
