#![cfg(feature = "syscall")]

//! These tests inject input into the real desktop session, so they are ignored by default.
//! Run them with `cargo test --test syscall -- --ignored` on a machine with a display.

use input_middleware::{
    button_state::MwheelState, devices::syscall::SysCallConfig, keyboardkeys::KeyboardKey,
    InputDevice, InputMiddleware,
};

#[test]
#[ignore = "injects input into the running desktop session"]
fn syscall_smoke() {
    fn assert_send_sync<T: Send + Sync + ?Sized>(_: &T) {}

    let mut device = InputMiddleware::new(InputDevice::SysCall(SysCallConfig::default()))
        .expect("connect to the display server");
    assert_send_sync(&device);

    device.mouse_move([0, 0]).unwrap();
    device.mouse_wheel(MwheelState::Released).unwrap();
    // Shift alone doesn't type anything.
    device.keyboard_keydown(KeyboardKey::KEY_LEFTSHIFT).unwrap();
    device.keyboard_keyup(KeyboardKey::KEY_LEFTSHIFT).unwrap();
}

#[test]
fn unsupported_key_is_an_error() {
    // Constructing a device needs a display; skip quietly on headless machines.
    let Ok(mut device) = InputMiddleware::new(InputDevice::SysCall(SysCallConfig::default()))
    else {
        return;
    };
    let err = device.keyboard_keydown(KeyboardKey::KEY_NONE).unwrap_err();
    assert_eq!(err.0.kind(), std::io::ErrorKind::Unsupported);
}

#[test]
fn syscall_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<input_middleware::devices::syscall::SysCall>();
}
