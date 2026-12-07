# Input Middleware

## Synopsis

Input Middleware is a crate that implements various input methods that act as a middleman between input devices and the computer.
Each method may have it's own way of connecting and communicating which is abstracted away in this crate.

```toml
input_middleware = { git = "https://github.com/dxshie/input_middleware" }
```

# Supported Devices

- ✅ Enigo (SysCall) [windows, linux (X11; Wayland with `syscall_wayland`)]
- ✅ QMP Qemu (TCP Stream)
- ✅ KMBox_Net (UDP)
- ✅ KMBox_A (USB HID)
- ❌ KMBox_B (COM)
- ... open a issue if you want more support or create a PR

# Example

## InputMiddleware dyn trait Abstraction

```rust
use input_middleware::devices::kmbox_net::KMBoxNetConfig;
use input_middleware::{InputDevice, InputMiddleware};

fn main() {
    let config = KMBoxNetConfig::new("192.168.2.188", 16824, "4E5C5A9B");
    let input_device = InputMiddleware::new(InputDevice::KMBoxNet(config));
    match input_device {
        Ok(mut input_device) => {
            input_device.mouse_move([50, 50]).expect("mouse to move");
        }
        Err(e) => {
            println!("Error: {:?}", e);
        }
    }
}
```

## Direct device usage (KMBox Net)

The IP, port and UUID are shown on the box's display.

```rust
use std::time::Duration;

use input_middleware::button_state::ButtonState;
use input_middleware::devices::kmbox_net::{KMBoxNet, KMBoxNetConfig};
use input_middleware::keyboardkeys::KeyboardKey;

fn main() {
    let config = KMBoxNetConfig::new("192.168.2.188", 16824, "4E5C5A9B");
    let mut km = KMBoxNet::new(config).expect("connect to KMBox Net");

    // Held buttons and keys stay held across commands, e.g. drag with the left button.
    km.mouse_left_click(ButtonState::Pressed).unwrap();
    km.mouse_move([50, 0]).unwrap();
    km.mouse_left_click(ButtonState::Released).unwrap();

    // Let the box move like a human over ~200ms.
    km.mouse_move_auto([-50, 0], Duration::from_millis(200)).unwrap();

    km.keyboard_keydown(KeyboardKey::KEY_LEFTSHIFT).unwrap();
    km.keyboard_keydown(KeyboardKey::KEY_A).unwrap();
    km.keyboard_keyup(KeyboardKey::KEY_A).unwrap();
    km.keyboard_keyup(KeyboardKey::KEY_LEFTSHIFT).unwrap();

    // Read the physical mouse/keyboard plugged into the box.
    let monitor = km.monitor(16900).unwrap();
    let report = monitor.recv().unwrap();
    println!("physical left button held: {}", report.mouse.left());
}
```

Also available: `mouse_move_bezier`, `mask_mouse` / `mask_keyboard_key` / `unmask_all`
(make the box ignore physical input), `reboot`.

`trace` / `trace_off` switch the box's hardware curve correction (the vendor's `kmNet_Trace`).
With it on, the box plays every `mouse_move` along a curve of up to 100 steps, so each move
takes that much longer while the box still acknowledges it on receipt: moves sent faster than
it plays them queue up inside it. Call `trace_off()` after connecting when moves have to land
at once (the setting cannot be read back).

## KMBox A (USB HID)

The VID and PID are shown on the box's display (`1A86`/`FE00` below are placeholders). On Linux your user needs write access to
the box's `/dev/hidraw*` node, e.g. via a udev rule:
`KERNEL=="hidraw*", ATTRS{idVendor}=="1a86", ATTRS{idProduct}=="fe00", TAG+="uaccess"`.

```rust
use input_middleware::devices::kmbox_a::{KMBoxA, KMBoxAConfig};

fn main() {
    let mut km = KMBoxA::new(KMBoxAConfig::new(0x1A86, 0xFE00)).expect("open KMBox A");
    km.mouse_move([10, -5]).unwrap();
}
```

## QEMU (QMP)

Start the guest with a QMP socket, e.g. `-qmp tcp:127.0.0.1:4444,server=on,wait=off`.

```rust
use input_middleware::devices::qmp::QMPConfig;
use input_middleware::keyboardkeys::KeyboardKey;
use input_middleware::{InputDevice, InputMiddleware};

fn main() {
    let config = QMPConfig::new("127.0.0.1", 4444);
    let mut qmp = InputMiddleware::new(InputDevice::QMP(config)).expect("QMP connection");
    qmp.mouse_move([10, -5]).unwrap();
    qmp.keyboard_keydown(KeyboardKey::KEY_A).unwrap();
    qmp.keyboard_keyup(KeyboardKey::KEY_A).unwrap();
}
```

## OS input (SysCall / enigo)

Uses X11 on Linux and SendInput on Windows. On a Wayland session (wlroots, Hyprland, ...) enable
`syscall_wayland` to send input through the compositor instead; it falls back to X11 when no
Wayland compositor is reachable. Only one backend is ever connected, so XWayland apps never get
events twice.

```toml
input_middleware = { git = "https://github.com/dxshie/input_middleware", features = ["syscall_wayland"] }
```

```rust
use input_middleware::devices::syscall::SysCallConfig;
use input_middleware::{InputDevice, InputMiddleware};

fn main() {
    // `SysCallConfig::new(settings)` takes full enigo `Settings` if you need them.
    let mut input = InputMiddleware::new(InputDevice::SysCall(SysCallConfig::default()))
        .expect("display server connection");
    input.mouse_move([10, 0]).unwrap();
}
```

## Async (tokio)

Enable the `tokio` feature for non-blocking QMP and KMBox Net. Devices built on blocking
OS/USB APIs (SysCall, KMBox A) are rejected with `Unsupported`, which hands the config back
so you can run them on a dedicated thread with the blocking API:

```rust
use input_middleware::async_device::{
    AsyncInputMiddleware, AsyncInputMiddlewareConnectionError, AsyncInputMiddlewareDeviceAction,
};
use input_middleware::{InputDevice, InputMiddleware};

async fn run(device: InputDevice) {
    match AsyncInputMiddleware::new(device).await {
        Ok(mut device) => device.mouse_move([5, 0]).await.unwrap(),
        Err(AsyncInputMiddlewareConnectionError::Unsupported(device)) => {
            std::thread::spawn(move || {
                let mut device = InputMiddleware::new(device).unwrap();
                device.mouse_move([5, 0]).unwrap();
            });
        }
        Err(e) => eprintln!("connection failed: {e}"),
    }
}
```

Every wait is bounded by the device's timeout, and cancelling a call (e.g. with
`tokio::time::timeout`) leaves the connection usable.

# Development

`nix develop` provides the Rust toolchain (and libxkbcommon for `syscall_wayland`).

```sh
nix develop
cargo test --all-features                    # no hardware needed (KMBox and QMP use mock devices)
cargo test --test syscall -- --ignored       # injects input into your desktop session
```

Tests against a real KMBox (they send input to the machine it is plugged into):

```sh
KMBOX_UUID=4E5C5A9B KMBOX_IP=192.168.2.188 KMBOX_PORT=16824 \
    cargo test --test kmbox_net_hw -- --ignored --test-threads=1
KMBOXA_VID=<vid> KMBOXA_PID=<pid> cargo test --test kmbox_a -- --ignored --test-threads=1
```
