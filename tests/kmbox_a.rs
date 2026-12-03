//! KMBox A tests. Report encoding is unit-tested in `src/devices/kmbox_a`; the ignored
//! tests here need a real box and send input to the machine it is plugged into:
//!
//! ```sh
//! KMBOXA_VID=<vid> KMBOXA_PID=<pid> cargo test --test kmbox_a -- --ignored --test-threads=1
//! ```
#![cfg(feature = "kmbox_a")]

use std::{thread::sleep, time::Duration};

use input_middleware::{
    button_state::{ButtonState, MwheelState},
    devices::kmbox_a::{KMBoxA, KMBoxAConfig},
    keyboardkeys::KeyboardKey,
    InputDevice, InputMiddleware,
};
use serial_test::serial;

#[test]
fn missing_device_is_not_found() {
    // Enumerates the real HID devices on this machine; no box uses this VID/PID.
    let err = KMBoxA::new(KMBoxAConfig::new(0xFFFF, 0xFFFE)).unwrap_err();
    assert_eq!(err.0.kind(), std::io::ErrorKind::NotFound, "{err}");
    assert!(err.to_string().contains("FFFF"), "{err}");
}

fn config() -> KMBoxAConfig {
    let id = |name: &str| {
        let v =
            std::env::var(name).unwrap_or_else(|_| panic!("set {name} (hex, shown on the box)"));
        u16::from_str_radix(v.trim_start_matches("0x"), 16).expect("hex VID/PID")
    };
    KMBoxAConfig::new(id("KMBOXA_VID"), id("KMBOXA_PID"))
}

fn connect() -> KMBoxA {
    KMBoxA::new(config()).expect("open KMBox A (on Linux, check hidraw permissions)")
}

#[test]
#[ignore = "needs a KMBox A"]
#[serial]
fn mouse_move_and_wheel() {
    let mut km = connect();
    km.mouse_move([20, 20]).unwrap();
    km.mouse_move([-20, -20]).unwrap();
    km.mouse_wheel(MwheelState::Up(2)).unwrap();
    km.mouse_wheel(MwheelState::Down(2)).unwrap();
}

#[test]
#[ignore = "needs a KMBox A"]
#[serial]
fn mouse_buttons() {
    let mut km = connect();
    type Click = fn(
        &mut KMBoxA,
        ButtonState,
    ) -> Result<(), input_middleware::devices::kmbox_a::errors::KMBoxASendError>;
    let buttons: [Click; 5] = [
        KMBoxA::mouse_left_click,
        KMBoxA::mouse_right_click,
        KMBoxA::mouse_middle_click,
        KMBoxA::mouse_side1_click,
        KMBoxA::mouse_side2_click,
    ];
    for click in buttons {
        click(&mut km, ButtonState::Pressed).unwrap();
        sleep(Duration::from_millis(50));
        click(&mut km, ButtonState::Released).unwrap();
    }
}

#[test]
#[ignore = "needs a KMBox A; types \"A\" on the target machine"]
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
#[ignore = "needs a KMBox A"]
#[serial]
fn through_input_middleware() {
    let mut device = InputMiddleware::new(InputDevice::KMBoxA(config())).unwrap();
    device.mouse_move([10, 10]).unwrap();
    device.mouse_move([-10, -10]).unwrap();
}
