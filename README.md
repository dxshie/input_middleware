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
- ✅ KMBox_Net (SOCKET)
- ❌ KMBox_B (COM) (i don't own that one feel free to do a PR)
- ... open a issue if you want more support or create a PR

# Example

## InputMiddleware dyn trait Abstraction

```rust
use input_middleware::devices::kmbox_net::KMBoxNetConfig;
use input_middleware::{InputDevice, InputMiddleware};

fn main() {
    let uuid = env!("KMBOX_UUID");
    let config = KMBoxNetConfig::default_with_uuid(uuid);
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

## Direct device usage

```rust
use input_middleware::devices::kmbox_net::{KMBoxNet, KMBoxNetConfig};

fn main() {
    let uuid = env!("KMBOX_UUID");
    let config = KMBoxNetConfig::default_with_uuid(uuid);
    let km = KMBoxNet::new(config);
    match km {
        Ok(mut km) => {
            km.mouse_move([1, 1]);
        }
        Err(_) => println!("Failed to connect to KMBox Net"),
    }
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

# Development

`nix develop` provides the Rust toolchain and the native libraries `enigo` needs (libxdo, X11).

```sh
nix develop
cargo test --lib --test qmp --test syscall   # no hardware needed
cargo test --test syscall -- --ignored       # injects input into your desktop session
```

The `kmbox_net` and `middleware` tests need a real device and `KMBOX_UUID` set at compile time.
