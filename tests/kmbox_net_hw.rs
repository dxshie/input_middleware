//! Tests against a real KMBox Net. They send input to the machine the box is plugged into.
//!
//! ```sh
//! KMBOX_UUID=4E5C5A9B KMBOX_IP=192.168.2.188 KMBOX_PORT=16824 \
//!     cargo test --test kmbox_net_hw -- --ignored --test-threads=1
//! ```
//! `KMBOX_IP` and `KMBOX_PORT` default to the box's factory settings.
#![cfg(feature = "kmbox_net")]

use std::{thread::sleep, time::Duration};

use input_middleware::{
    button_state::{ButtonState, MwheelState},
    devices::kmbox_net::{KMBoxNet, KMBoxNetConfig},
    keyboardkeys::KeyboardKey,
    InputDevice, InputMiddleware,
};
use serial_test::serial;

fn config() -> KMBoxNetConfig {
    let uuid = std::env::var("KMBOX_UUID").expect("set KMBOX_UUID to the UUID shown on the box");
    let mut config = KMBoxNetConfig::default_with_uuid(&uuid);
    if let Ok(ip) = std::env::var("KMBOX_IP") {
        config.ip = ip;
    }
    if let Ok(port) = std::env::var("KMBOX_PORT") {
        config.port = port.parse().expect("KMBOX_PORT must be a port number");
    }
    config
}

fn connect() -> KMBoxNet {
    KMBoxNet::new(config()).expect("connect to KMBox Net")
}

fn click(
    km: &mut KMBoxNet,
    f: fn(
        &mut KMBoxNet,
        ButtonState,
    ) -> Result<(), input_middleware::devices::kmbox_net::errors::KMBoxNetSendError>,
) {
    f(km, ButtonState::Pressed).unwrap();
    sleep(Duration::from_millis(50));
    f(km, ButtonState::Released).unwrap();
}

#[test]
#[ignore = "needs a KMBox Net"]
#[serial]
fn mouse_move() {
    // Large and slow enough to see on the target machine.
    let mut km = connect();
    km.mouse_move([200, 200]).unwrap();
    sleep(Duration::from_millis(500));
    km.mouse_move([-200, -200]).unwrap();
}

#[test]
#[ignore = "needs a KMBox Net"]
#[serial]
fn mouse_buttons() {
    let mut km = connect();
    click(&mut km, KMBoxNet::mouse_left_click);
    click(&mut km, KMBoxNet::mouse_right_click);
    click(&mut km, KMBoxNet::mouse_middle_click);
    click(&mut km, KMBoxNet::mouse_side1_click);
    click(&mut km, KMBoxNet::mouse_side2_click);
}

#[test]
#[ignore = "needs a KMBox Net"]
#[serial]
fn mouse_wheel() {
    let mut km = connect();
    km.mouse_wheel(MwheelState::Up(3)).unwrap();
    km.mouse_wheel(MwheelState::Down(3)).unwrap();
}

#[test]
#[ignore = "needs a KMBox Net"]
#[serial]
fn mouse_move_auto_and_bezier() {
    let mut km = connect();
    km.mouse_move_auto([100, 0], Duration::from_millis(200))
        .unwrap();
    km.mouse_move_bezier([-100, 0], Duration::from_millis(200), [-30, 40], [-70, 40])
        .unwrap();
}

#[test]
#[ignore = "needs a KMBox Net; types \"A\" on the target machine"]
#[serial]
fn keyboard_shift_a() {
    let mut km = connect();
    km.keyboard_keydown(KeyboardKey::KEY_LEFTSHIFT).unwrap();
    km.keyboard_keydown(KeyboardKey::KEY_A).unwrap();
    sleep(Duration::from_millis(30));
    km.keyboard_keyup(KeyboardKey::KEY_A).unwrap();
    km.keyboard_keyup(KeyboardKey::KEY_LEFTSHIFT).unwrap();
}

#[test]
#[ignore = "needs a KMBox Net; prints physical input for 10 seconds"]
#[serial]
fn monitor_physical_input() {
    let mut km = connect();
    let monitor = km
        .monitor(16900)
        .expect("enable monitor (is the firewall open?)");
    let stop = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < stop {
        match monitor.recv() {
            Ok(report) => println!("{report:?}"),
            Err(e) => println!("no report: {e}"),
        }
    }
    km.stop_monitor().unwrap();
}

#[test]
#[ignore = "needs a KMBox Net"]
#[serial]
fn through_input_middleware() {
    let mut device = InputMiddleware::new(InputDevice::KMBoxNet(config())).unwrap();
    device.mouse_move([10, 10]).unwrap();
    device.mouse_move([-10, -10]).unwrap();
}

#[test]
#[ignore = "needs a KMBox Net; reboots it"]
#[serial]
fn reboot() {
    connect().reboot().unwrap();
}
