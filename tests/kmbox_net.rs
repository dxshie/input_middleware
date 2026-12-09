//! KMBox Net tests against a mock box on localhost. Hardware tests are in `kmbox_net_hw.rs`.
#![cfg(feature = "kmbox_net")]

use std::{
    io::ErrorKind,
    net::{SocketAddr, UdpSocket},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use input_middleware::{
    button_state::{ButtonState, MwheelState},
    devices::kmbox_net::{mouse_mask, KMBoxNet, KMBoxNetConfig, TraceCurve},
    keyboardkeys::KeyboardKey,
    InputDevice, InputMiddleware,
};

const UUID: &str = "4E5C5A9B";
const MAC: u32 = 0x4E5C_5A9B;

const CONNECT: u32 = 0xaf3c_2828;
const MOUSE_MOVE: u32 = 0xaede_7345;
const MOUSE_LEFT: u32 = 0x9823_ae8d;
const MOUSE_MIDDLE: u32 = 0x97a3_ae8d;
const MOUSE_RIGHT: u32 = 0x238d_8212;
const MOUSE_WHEEL: u32 = 0xffee_ad38;
const MOUSE_AUTOMOVE: u32 = 0xaede_7346;
const KEYBOARD_ALL: u32 = 0x123c_2c2f;
const REBOOT: u32 = 0xaa88_55aa;
const BEZIER_MOVE: u32 = 0xa238_455a;
const MONITOR: u32 = 0x2738_8020;
const MASK_MOUSE: u32 = 0x2323_4343;
const UNMASK_ALL: u32 = 0x2334_4343;
const TRACE: u32 = 0xbbcd_ddac;

/// A received packet, decoded just enough to assert on.
#[derive(Debug, Clone)]
struct Packet(Vec<u8>);

impl Packet {
    fn u32_at(&self, i: usize) -> u32 {
        u32::from_le_bytes(self.0[i..i + 4].try_into().unwrap())
    }
    fn i32_at(&self, i: usize) -> i32 {
        i32::from_le_bytes(self.0[i..i + 4].try_into().unwrap())
    }
    fn mac(&self) -> u32 {
        self.u32_at(0)
    }
    fn rand(&self) -> u32 {
        self.u32_at(4)
    }
    fn index(&self) -> u32 {
        self.u32_at(8)
    }
    fn cmd(&self) -> u32 {
        self.u32_at(12)
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    /// soft_mouse_t: (buttons, x, y, wheel)
    fn mouse(&self) -> (i32, i32, i32, i32) {
        assert_eq!(self.len(), 72, "not a mouse packet: {self:?}");
        (
            self.i32_at(16),
            self.i32_at(20),
            self.i32_at(24),
            self.i32_at(28),
        )
    }
    fn bezier_points(&self) -> [i32; 4] {
        [
            self.i32_at(32),
            self.i32_at(36),
            self.i32_at(40),
            self.i32_at(44),
        ]
    }
    /// soft_keyboard_t: (modifiers, keys)
    fn keyboard(&self) -> (u8, [u8; 10]) {
        assert_eq!(self.len(), 28, "not a keyboard packet: {self:?}");
        assert_eq!(self.0[17], 0, "reserved byte");
        (self.0[16], self.0[18..28].try_into().unwrap())
    }
}

/// Decides how the mock answers a packet: a list of (delay, datagram) to send back.
type Responder = fn(&Packet) -> Vec<(Duration, Vec<u8>)>;

/// The real box echoes the request header.
fn echo(p: &Packet) -> Vec<(Duration, Vec<u8>)> {
    vec![(Duration::ZERO, p.0[..16].to_vec())]
}

struct MockBox {
    addr: SocketAddr,
    received: Receiver<Packet>,
}

impl MockBox {
    fn start(respond: Responder) -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = socket.local_addr().unwrap();
        let (tx, received) = mpsc::channel();
        thread::spawn(move || {
            let mut buf = [0u8; 2048];
            while let Ok((n, from)) = socket.recv_from(&mut buf) {
                let packet = Packet(buf[..n].to_vec());
                let replies = respond(&packet);
                if tx.send(packet).is_err() {
                    break;
                }
                for (delay, reply) in replies {
                    thread::sleep(delay);
                    let _ = socket.send_to(&reply, from);
                }
            }
        });
        Self { addr, received }
    }

    fn config(&self) -> KMBoxNetConfig {
        KMBoxNetConfig::new("127.0.0.1", self.addr.port(), UUID).set_timeout(Duration::from_secs(2))
    }

    fn connect(&self) -> KMBoxNet {
        let km = KMBoxNet::new(self.config()).expect("connect to mock");
        assert_eq!(self.next().cmd(), CONNECT);
        km
    }

    fn next(&self) -> Packet {
        self.received
            .recv_timeout(Duration::from_secs(2))
            .expect("mock received no packet")
    }
}

#[test]
fn connect_sends_header_with_uuid() {
    let mock = MockBox::start(echo);
    KMBoxNet::new(mock.config()).unwrap();
    let p = mock.next();
    assert_eq!(p.len(), 16);
    assert_eq!(p.mac(), MAC);
    assert_eq!(p.index(), 0);
    assert_eq!(p.cmd(), CONNECT);
}

#[test]
fn invalid_uuid_is_rejected_before_sending() {
    let mock = MockBox::start(echo);
    let config = KMBoxNetConfig::new("127.0.0.1", mock.addr.port(), "XXXXXXXX");
    let err = KMBoxNet::new(config).unwrap_err();
    assert_eq!(err.0.kind(), ErrorKind::InvalidInput);
    assert!(mock
        .received
        .recv_timeout(Duration::from_millis(100))
        .is_err());
}

#[test]
fn silent_box_times_out_on_connect() {
    fn silent(_: &Packet) -> Vec<(Duration, Vec<u8>)> {
        vec![]
    }
    let mock = MockBox::start(silent);
    let start = Instant::now();
    let err = KMBoxNet::new(mock.config().set_timeout(Duration::from_millis(200))).unwrap_err();
    assert_eq!(err.0.kind(), ErrorKind::TimedOut);
    assert!(err.to_string().contains("uuid"), "{err}");
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn mouse_move_sends_relative_delta_once() {
    let mock = MockBox::start(echo);
    let mut km = mock.connect();

    km.mouse_move([5, -7]).unwrap();
    let p = mock.next();
    assert_eq!((p.mac(), p.index(), p.cmd()), (MAC, 1, MOUSE_MOVE));
    assert_eq!(p.mouse(), (0, 5, -7, 0));

    // The delta must not be re-sent with the next command.
    km.mouse_left_click(ButtonState::Pressed).unwrap();
    let p = mock.next();
    assert_eq!(p.index(), 2);
    assert_eq!(p.mouse(), (0x01, 0, 0, 0));
}

#[test]
fn buttons_are_a_persistent_bitmask() {
    let mock = MockBox::start(echo);
    let mut km = mock.connect();

    let step = |result: Result<(), _>, cmd: u32, buttons: i32| {
        let _: () = result.unwrap();
        let p = mock.next();
        assert_eq!(p.cmd(), cmd);
        assert_eq!(p.mouse().0, buttons, "after {cmd:#x}");
    };
    step(km.mouse_left_click(ButtonState::Pressed), MOUSE_LEFT, 0x01);
    step(
        km.mouse_right_click(ButtonState::Pressed),
        MOUSE_RIGHT,
        0x03,
    );
    step(
        km.mouse_middle_click(ButtonState::Pressed),
        MOUSE_MIDDLE,
        0x07,
    );
    step(km.mouse_left_click(ButtonState::Released), MOUSE_LEFT, 0x06);
    // The vendor library sends side buttons with the right-button command code.
    step(
        km.mouse_side1_click(ButtonState::Pressed),
        MOUSE_RIGHT,
        0x0E,
    );
    step(
        km.mouse_side2_click(ButtonState::Pressed),
        MOUSE_RIGHT,
        0x1E,
    );
    step(
        km.mouse_right_click(ButtonState::Released),
        MOUSE_RIGHT,
        0x1C,
    );

    // Moving keeps held buttons held.
    km.mouse_move([1, 2]).unwrap();
    assert_eq!(mock.next().mouse(), (0x1C, 1, 2, 0));
}

#[test]
fn wheel_sends_signed_amount_once() {
    let mock = MockBox::start(echo);
    let mut km = mock.connect();

    km.mouse_wheel(MwheelState::Up(3)).unwrap();
    let p = mock.next();
    assert_eq!(p.cmd(), MOUSE_WHEEL);
    assert_eq!(p.mouse(), (0, 0, 0, 3));

    km.mouse_wheel(MwheelState::Down(2)).unwrap();
    assert_eq!(mock.next().mouse(), (0, 0, 0, -2));

    km.mouse_move([0, 1]).unwrap();
    assert_eq!(mock.next().mouse().3, 0);
}

#[test]
fn keyboard_sends_hid_codes_and_modifier_bits() {
    let mock = MockBox::start(echo);
    let mut km = mock.connect();
    let expect = |modifiers: u8, keys: &[u8]| {
        let p = mock.next();
        assert_eq!(p.cmd(), KEYBOARD_ALL);
        let mut expected = [0u8; 10];
        expected[..keys.len()].copy_from_slice(keys);
        assert_eq!(p.keyboard(), (modifiers, expected));
    };

    km.keyboard_keydown(KeyboardKey::KEY_LEFTSHIFT).unwrap();
    expect(0x02, &[]);
    km.keyboard_keydown(KeyboardKey::KEY_A).unwrap();
    expect(0x02, &[0x04]);
    km.keyboard_keydown(KeyboardKey::KEY_F1).unwrap();
    expect(0x02, &[0x04, 0x3A]);
    km.keyboard_keydown(KeyboardKey::KEY_RIGHT_GUI).unwrap();
    expect(0x82, &[0x04, 0x3A]);
    km.keyboard_keyup(KeyboardKey::KEY_A).unwrap();
    expect(0x82, &[0x3A]);
    km.keyboard_keyup(KeyboardKey::KEY_LEFTSHIFT).unwrap();
    expect(0x80, &[0x3A]);
    // Keys after the first gap in the HID table must use their HID code, not enum order.
    km.keyboard_keydown(KeyboardKey::KEY_KEYPAD_00).unwrap();
    expect(0x80, &[0x3A, 0xB0]);
}

#[test]
fn non_keys_are_rejected_without_sending() {
    let mock = MockBox::start(echo);
    let mut km = mock.connect();

    let err = km.keyboard_keydown(KeyboardKey::KEY_NONE).unwrap_err();
    assert_eq!(err.0.kind(), ErrorKind::InvalidInput);

    km.keyboard_keydown(KeyboardKey::KEY_B).unwrap();
    let p = mock.next();
    assert_eq!(p.index(), 1);
    assert_eq!(p.keyboard().1[0], 0x05);
}

#[test]
fn stale_reply_is_not_taken_for_the_current_one() {
    // Command 1 gets no reply (times out). When command 2 arrives, the late reply to
    // command 1 is sent first and the real reply only after a delay.
    fn late(p: &Packet) -> Vec<(Duration, Vec<u8>)> {
        let mut stale = p.0[..16].to_vec();
        stale[8..12].copy_from_slice(&1u32.to_le_bytes());
        match p.index() {
            1 => vec![],
            2 => vec![
                (Duration::ZERO, stale),
                (Duration::from_millis(150), p.0[..16].to_vec()),
            ],
            _ => echo(p),
        }
    }
    let mock = MockBox::start(late);
    let mut km = KMBoxNet::new(mock.config().set_timeout(Duration::from_millis(300))).unwrap();
    mock.next();

    let err = km.mouse_move([1, 0]).unwrap_err();
    assert!(
        matches!(err.0.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
        "{err:?}"
    );
    mock.next();

    let start = Instant::now();
    km.mouse_move([2, 0]).unwrap();
    assert!(
        start.elapsed() >= Duration::from_millis(100),
        "returned on the stale reply instead of waiting for its own"
    );
}

#[test]
fn auto_and_bezier_moves_pass_duration_in_rand() {
    let mock = MockBox::start(echo);
    let mut km = mock.connect();

    km.mouse_move_auto([100, -50], Duration::from_millis(250))
        .unwrap();
    let p = mock.next();
    assert_eq!((p.cmd(), p.rand()), (MOUSE_AUTOMOVE, 250));
    assert_eq!(p.mouse(), (0, 100, -50, 0));

    km.mouse_move_bezier([10, 20], Duration::from_millis(40), [1, 2], [3, 4])
        .unwrap();
    let p = mock.next();
    assert_eq!((p.cmd(), p.rand()), (BEZIER_MOVE, 40));
    assert_eq!(p.mouse(), (0, 10, 20, 0));
    assert_eq!(p.bezier_points(), [1, 2, 3, 4]);
}

#[test]
fn masking_physical_input() {
    let mock = MockBox::start(echo);
    let mut km = mock.connect();
    let expect = |cmd: u32, rand: u32| {
        let p = mock.next();
        assert_eq!((p.len(), p.cmd(), p.rand()), (16, cmd, rand));
    };

    km.mask_mouse(mouse_mask::LEFT | mouse_mask::X).unwrap();
    expect(MASK_MOUSE, 0x21);
    km.mask_keyboard_key(KeyboardKey::KEY_A).unwrap();
    expect(MASK_MOUSE, 0x21 | 0x04 << 8);
    km.unmask_keyboard_key(KeyboardKey::KEY_A).unwrap();
    expect(UNMASK_ALL, 0x21 | 0x04 << 8);
    km.unmask_all().unwrap();
    expect(UNMASK_ALL, 0);
    km.mask_keyboard_key(KeyboardKey::KEY_B).unwrap();
    expect(MASK_MOUSE, 0x05 << 8);
}

#[test]
fn trace_sends_curve_and_steps_in_rand() {
    let mock = MockBox::start(echo);
    let mut km = mock.connect();
    let expect = |rand: u32| {
        let p = mock.next();
        assert_eq!((p.len(), p.cmd(), p.rand()), (16, TRACE, rand));
    };

    // kmNet_Trace: rand = type << 24 | value
    km.trace(TraceCurve::BezierRealtime, 25).unwrap();
    expect(2 << 24 | 25);
    km.trace(TraceCurve::RmRt, 16).unwrap();
    expect(3 << 24 | 16);
    // the box takes at most 100 steps; 0 would switch it off
    km.trace(TraceCurve::Missile, 250).unwrap();
    expect(1 << 24 | 100);
    km.trace(TraceCurve::Bezier, 0).unwrap();
    expect(1);
    // a value of 0 turns the hardware correction off
    km.trace_off().unwrap();
    expect(0);
}

#[test]
fn monitor_enables_reports_and_parses_them() {
    let mock = MockBox::start(echo);
    let mut km = mock.connect();
    let port = UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    let monitor = km.monitor(port).unwrap();
    let p = mock.next();
    assert_eq!(
        (p.len(), p.cmd(), p.rand()),
        (16, MONITOR, u32::from(port) | 0xaa55 << 16)
    );

    // Pretend to be the box sending a report: left + side2 held, moved (3, -4), 'a' held.
    let mut report = [0u8; 20];
    report[1] = 0x11;
    report[2..4].copy_from_slice(&3i16.to_le_bytes());
    report[4..6].copy_from_slice(&(-4i16).to_le_bytes());
    report[10] = 0x04;
    UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .send_to(&report, ("127.0.0.1", port))
        .unwrap();

    let got = monitor.recv().unwrap();
    assert!(got.mouse.left() && got.mouse.side2() && !got.mouse.right());
    assert_eq!((got.mouse.x, got.mouse.y), (3, -4));
    assert!(got.keyboard.is_pressed(KeyboardKey::KEY_A));

    km.stop_monitor().unwrap();
    let p = mock.next();
    assert_eq!((p.cmd(), p.rand()), (MONITOR, 0));

    assert_eq!(km.monitor(0).unwrap_err().0.kind(), ErrorKind::InvalidInput);
}

#[test]
fn reboot_sends_header_only() {
    let mock = MockBox::start(echo);
    let km = mock.connect();
    km.reboot().unwrap();
    let p = mock.next();
    assert_eq!((p.len(), p.cmd()), (16, REBOOT));
}

#[test]
fn works_through_input_middleware() {
    fn assert_send_sync<T: Send + Sync + ?Sized>(_: &T) {}

    let mock = MockBox::start(echo);
    let mut device = InputMiddleware::new(InputDevice::KMBoxNet(mock.config())).unwrap();
    assert_send_sync(&device);
    assert_eq!(mock.next().cmd(), CONNECT);

    device.mouse_side1_click(ButtonState::Pressed).unwrap();
    assert_eq!(mock.next().mouse().0, 0x08);
    device.mouse_wheel_click(ButtonState::Pressed).unwrap();
    let p = mock.next();
    assert_eq!((p.cmd(), p.mouse().0), (MOUSE_MIDDLE, 0x0C));

    thread::spawn(move || device.mouse_move([1, 1]).unwrap())
        .join()
        .unwrap();
    assert_eq!(mock.next().mouse(), (0x0C, 1, 1, 0));
}

#[cfg(feature = "tokio")]
mod async_tests {
    use super::*;
    use input_middleware::{
        async_device::{AsyncInputDevice, AsyncInputMiddleware, AsyncInputMiddlewareDeviceAction},
        devices::kmbox_net::AsyncKMBoxNet,
    };
    use std::sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    };

    async fn connect(mock: &MockBox) -> AsyncKMBoxNet {
        let km = AsyncKMBoxNet::new(mock.config()).await.unwrap();
        assert_eq!(mock.next().cmd(), CONNECT);
        km
    }

    #[tokio::test]
    async fn sends_same_packets_as_blocking_client() {
        let mock = MockBox::start(echo);
        let mut km = connect(&mock).await;

        km.mouse_left_click(ButtonState::Pressed).await.unwrap();
        let p = mock.next();
        assert_eq!(
            (p.index(), p.cmd(), p.mouse()),
            (1, MOUSE_LEFT, (0x01, 0, 0, 0))
        );
        km.mouse_move([4, -2]).await.unwrap();
        assert_eq!(mock.next().mouse(), (0x01, 4, -2, 0));
        km.mouse_side1_click(ButtonState::Pressed).await.unwrap();
        let p = mock.next();
        assert_eq!((p.cmd(), p.mouse().0), (MOUSE_RIGHT, 0x09));
        km.mouse_wheel(MwheelState::Down(2)).await.unwrap();
        assert_eq!(mock.next().mouse(), (0x09, 0, 0, -2));
        km.keyboard_keydown(KeyboardKey::KEY_LEFTSHIFT)
            .await
            .unwrap();
        km.keyboard_keydown(KeyboardKey::KEY_A).await.unwrap();
        mock.next();
        let mut keys = [0u8; 10];
        keys[0] = 0x04;
        assert_eq!(mock.next().keyboard(), (0x02, keys));

        km.mouse_move_auto([10, 0], Duration::from_millis(120))
            .await
            .unwrap();
        let p = mock.next();
        assert_eq!((p.cmd(), p.rand()), (MOUSE_AUTOMOVE, 120));
        km.mask_mouse(mouse_mask::WHEEL).await.unwrap();
        let p = mock.next();
        assert_eq!((p.cmd(), p.rand()), (MASK_MOUSE, 0x80));
        km.trace(TraceCurve::Bezier, 30).await.unwrap();
        let p = mock.next();
        assert_eq!((p.len(), p.cmd(), p.rand()), (16, TRACE, 30));
        km.trace_off().await.unwrap();
        let p = mock.next();
        assert_eq!((p.cmd(), p.rand()), (TRACE, 0));
    }

    #[tokio::test]
    async fn opens_through_async_input_middleware() {
        let mock = MockBox::start(echo);
        let mut device = AsyncInputMiddleware::new(InputDevice::KMBoxNet(mock.config()))
            .await
            .unwrap();
        assert!(matches!(device, AsyncInputDevice::KMBoxNet(_)));
        mock.next();
        tokio::spawn(async move { device.mouse_move([1, 1]).await })
            .await
            .unwrap()
            .unwrap();
        assert_eq!(mock.next().mouse(), (0, 1, 1, 0));
    }

    /// On a single-threaded runtime, other tasks keep running while a command waits.
    #[tokio::test(flavor = "current_thread")]
    async fn waiting_for_a_reply_does_not_block_the_runtime() {
        fn slow(p: &Packet) -> Vec<(Duration, Vec<u8>)> {
            let delay = if p.cmd() == CONNECT { 0 } else { 200 };
            vec![(Duration::from_millis(delay), p.0[..16].to_vec())]
        }
        let mock = MockBox::start(slow);
        let mut km = connect(&mock).await;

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
        km.mouse_move([1, 1]).await.unwrap();
        ticker.abort();
        let ticks = ticks.load(Ordering::Relaxed);
        assert!(
            ticks >= 10,
            "runtime was blocked: only {ticks} ticks in ~200ms"
        );
    }

    #[tokio::test]
    async fn cancelled_call_reply_is_not_taken_for_the_next() {
        // Reply to command 1 comes after it was cancelled; command 2's reply comes later.
        fn late(p: &Packet) -> Vec<(Duration, Vec<u8>)> {
            let delay = match p.index() {
                1 => 300,
                2 => 150,
                _ => 0,
            };
            vec![(Duration::from_millis(delay), p.0[..16].to_vec())]
        }
        let mock = MockBox::start(late);
        let mut km = connect(&mock).await;

        let cancelled =
            tokio::time::timeout(Duration::from_millis(50), km.mouse_move([1, 0])).await;
        assert!(cancelled.is_err(), "call should have been cancelled");

        let start = Instant::now();
        km.mouse_move([2, 0]).await.unwrap();
        // Reply 1 arrives ~250ms in, reply 2 ~400ms in.
        assert!(
            start.elapsed() >= Duration::from_millis(330),
            "returned on the stale reply after {:?}",
            start.elapsed()
        );
    }

    #[tokio::test]
    async fn monitor_reports_arrive() {
        let mock = MockBox::start(echo);
        let mut km = connect(&mock).await;
        let port = UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let monitor = km.monitor(port).await.unwrap();
        assert_eq!(mock.next().cmd(), MONITOR);

        let mut report = [0u8; 20];
        report[1] = 0x02;
        UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .send_to(&report, ("127.0.0.1", port))
            .unwrap();
        let got = tokio::time::timeout(Duration::from_secs(2), monitor.recv())
            .await
            .expect("report")
            .unwrap();
        assert!(got.mouse.right());
    }

    #[tokio::test]
    async fn silent_box_times_out() {
        fn silent(_: &Packet) -> Vec<(Duration, Vec<u8>)> {
            vec![]
        }
        let mock = MockBox::start(silent);
        let start = Instant::now();
        let err = AsyncKMBoxNet::new(mock.config().set_timeout(Duration::from_millis(200)))
            .await
            .unwrap_err();
        assert_eq!(err.0.kind(), ErrorKind::TimedOut);
        assert!(err.to_string().contains("uuid"), "{err}");
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
