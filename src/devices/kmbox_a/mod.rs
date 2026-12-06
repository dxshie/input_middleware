//! KMBox A: a USB passthrough box controlled over USB HID.
//!
//! Protocol reference: <https://github.com/kvmaibox/kmboxA> (`kmboxdll/kmboxApi.cpp`).
//!
//! On Linux the user needs write access to the box's `/dev/hidraw*` node, e.g. with a
//! udev rule such as
//! `KERNEL=="hidraw*", ATTRS{idVendor}=="<vid>", ATTRS{idProduct}=="<pid>", MODE="0660", TAG+="uaccess"`.

use std::{
    io,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use hidapi::HidApi;
use log::{debug, info, trace};

use crate::{
    button_state::{ButtonState, MwheelState},
    errors::InputMiddlewareSendError,
    hid::{key_code, KeyboardReport},
    keyboardkeys::KeyboardKey,
    InputMiddlewareDeviceAction,
};

use errors::{hid_to_io, KMBoxAConnectionError, KMBoxASendError};
use protocol::{button, Report, REPORT_LEN, VENDOR_USAGE_PAGE};

pub mod errors;
mod protocol;

#[derive(Debug, Clone)]
pub struct KMBoxAConfig {
    /// USB vendor ID, shown on the box's display.
    pub vid: u16,
    /// USB product ID, shown on the box's display.
    pub pid: u16,
    /// Pause after each report so the box keeps up. The vendor library uses 1 ms.
    pub write_delay: Duration,
}

impl KMBoxAConfig {
    pub fn new(vid: u16, pid: u16) -> Self {
        Self {
            vid,
            pid,
            write_delay: Duration::from_millis(1),
        }
    }

    pub fn set_write_delay(mut self, write_delay: Duration) -> Self {
        self.write_delay = write_delay;
        self
    }
}

/// Where reports go: the HID device, or a recorder in tests.
pub(crate) trait ReportWriter: Send {
    fn write_report(&mut self, report: &Report) -> io::Result<()>;
}

impl ReportWriter for hidapi::HidDevice {
    fn write_report(&mut self, report: &Report) -> io::Result<()> {
        let written = self.write(report).map_err(hid_to_io)?;
        if written != REPORT_LEN {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                format!("KMBox A accepted {written} of {REPORT_LEN} bytes"),
            ));
        }
        Ok(())
    }
}

/// A connection to a KMBox A.
///
/// Like the vendor library, this keeps the state of the simulated mouse buttons and
/// keyboard, so held buttons and keys stay held across commands.
pub struct KMBoxA {
    // `HidDevice` is `Send` but not `Sync`. Every method takes `&mut self`, so the
    // mutex is only accessed through `get_mut` and never actually locked.
    writer: Mutex<Box<dyn ReportWriter>>,
    write_delay: Duration,
    buttons: u8,
    keyboard: KeyboardReport,
}

impl std::fmt::Debug for KMBoxA {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KMBoxA")
            .field("buttons", &self.buttons)
            .field("keyboard", &self.keyboard)
            .finish_non_exhaustive()
    }
}

impl KMBoxA {
    /// Open the box's vendor HID interface by VID/PID.
    pub fn new(config: KMBoxAConfig) -> Result<Self, KMBoxAConnectionError> {
        let api = HidApi::new().map_err(hid_to_io)?;
        let info = api
            .device_list()
            .find(|d| {
                d.vendor_id() == config.vid
                    && d.product_id() == config.pid
                    && d.usage_page() == VENDOR_USAGE_PAGE
            })
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!(
                        "no KMBox A with VID {:04X} PID {:04X} found (looking for its \
                         vendor interface, usage page {VENDOR_USAGE_PAGE:04X})",
                        config.vid, config.pid
                    ),
                )
            })?;
        debug!("opening KMBox A at {:?}", info.path());
        let device = info.open_device(&api).map_err(hid_to_io)?;
        info!("KMBox A connected ({:04X}:{:04X})", config.vid, config.pid);
        Ok(Self::with_writer(Box::new(device), config.write_delay))
    }

    pub(crate) fn with_writer(writer: Box<dyn ReportWriter>, write_delay: Duration) -> Self {
        Self {
            writer: Mutex::new(writer),
            write_delay,
            buttons: 0,
            keyboard: KeyboardReport::default(),
        }
    }

    pub fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), KMBoxASendError> {
        self.keyboard.press(hid(key)?);
        self.send(&protocol::keyboard_report(&self.keyboard))
    }

    pub fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), KMBoxASendError> {
        self.keyboard.release(hid(key)?);
        self.send(&protocol::keyboard_report(&self.keyboard))
    }

    pub fn mouse_left_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxASendError> {
        self.button(button::LEFT, state.into())
    }

    pub fn mouse_right_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxASendError> {
        self.button(button::RIGHT, state.into())
    }

    pub fn mouse_middle_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxASendError> {
        self.button(button::MIDDLE, state.into())
    }

    /// Back / "mouse 4".
    pub fn mouse_side1_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxASendError> {
        self.button(button::SIDE1, state.into())
    }

    /// Forward / "mouse 5".
    pub fn mouse_side2_click(
        &mut self,
        state: impl Into<ButtonState>,
    ) -> Result<(), KMBoxASendError> {
        self.button(button::SIDE2, state.into())
    }

    /// Scroll the wheel; positive is up. Amounts beyond ±127 are sent as several reports.
    pub fn mouse_wheel(&mut self, state: impl Into<MwheelState>) -> Result<(), KMBoxASendError> {
        let mut remaining: i32 = state.into().into();
        loop {
            let step = remaining.clamp(-127, 127);
            remaining -= step;
            self.send(&protocol::mouse_report(self.buttons, 0, 0, step as i8))?;
            if remaining == 0 {
                return Ok(());
            }
        }
    }

    /// Move relative to the current position. +x is right, +y is down.
    /// Distances beyond ±32767 are sent as several reports.
    pub fn mouse_move(&mut self, position: impl Into<[i32; 2]>) -> Result<(), KMBoxASendError> {
        let [mut x, mut y] = position.into();
        loop {
            let (sx, sy) = (x.clamp(-32767, 32767), y.clamp(-32767, 32767));
            x -= sx;
            y -= sy;
            self.send(&protocol::mouse_report(
                self.buttons,
                sx as i16,
                sy as i16,
                0,
            ))?;
            if x == 0 && y == 0 {
                return Ok(());
            }
        }
    }

    fn button(&mut self, bit: u8, state: ButtonState) -> Result<(), KMBoxASendError> {
        match state {
            ButtonState::Pressed => self.buttons |= bit,
            ButtonState::Released => self.buttons &= !bit,
        }
        self.send(&protocol::mouse_report(self.buttons, 0, 0, 0))
    }

    fn send(&mut self, report: &Report) -> Result<(), KMBoxASendError> {
        trace!("KMBox A send {:02X?}", &report[..16]);
        self.writer
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .write_report(report)?;
        if !self.write_delay.is_zero() {
            std::thread::sleep(self.write_delay);
        }
        Ok(())
    }
}

fn hid(key: KeyboardKey) -> Result<u8, KMBoxASendError> {
    key_code(key).ok_or_else(|| {
        KMBoxASendError(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{key:?} is not a key"),
        ))
    })
}

impl InputMiddlewareDeviceAction for KMBoxA {
    fn keyboard_keydown(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        Ok(self.keyboard_keydown(key)?)
    }

    fn keyboard_keyup(&mut self, key: KeyboardKey) -> Result<(), InputMiddlewareSendError> {
        Ok(self.keyboard_keyup(key)?)
    }

    fn mouse_left_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_left_click(state)?)
    }

    fn mouse_right_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_right_click(state)?)
    }

    fn mouse_middle_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_middle_click(state)?)
    }

    fn mouse_side1_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_side1_click(state)?)
    }

    fn mouse_side2_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_side2_click(state)?)
    }

    fn mouse_wheel_click(&mut self, state: ButtonState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_middle_click(state)?)
    }

    fn mouse_wheel(&mut self, state: MwheelState) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_wheel(state)?)
    }

    fn mouse_move(&mut self, pos: [i32; 2]) -> Result<(), InputMiddlewareSendError> {
        Ok(self.mouse_move(pos)?)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone, Default)]
    struct Recorder(Arc<Mutex<Vec<Report>>>);

    impl ReportWriter for Recorder {
        fn write_report(&mut self, report: &Report) -> io::Result<()> {
            self.0.lock().unwrap().push(*report);
            Ok(())
        }
    }

    impl Recorder {
        fn take(&self) -> Vec<Report> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
    }

    fn device() -> (KMBoxA, Recorder) {
        let rec = Recorder::default();
        (
            KMBoxA::with_writer(Box::new(rec.clone()), Duration::ZERO),
            rec,
        )
    }

    /// (buttons, x, y, wheel) of a mouse report.
    fn mouse(r: &Report) -> (u8, i16, i16, i8) {
        assert_eq!(&r[1..5], &[0xBB, 0x03, 0x07, 0x02], "not a mouse report");
        (
            r[5],
            i16::from_le_bytes([r[6], r[7]]),
            i16::from_le_bytes([r[8], r[9]]),
            r[10] as i8,
        )
    }

    #[test]
    fn buttons_are_a_persistent_bitmask_with_vendor_bits() {
        let (mut km, rec) = device();
        km.mouse_left_click(ButtonState::Pressed).unwrap();
        km.mouse_right_click(ButtonState::Pressed).unwrap();
        km.mouse_middle_click(ButtonState::Pressed).unwrap();
        km.mouse_side1_click(ButtonState::Pressed).unwrap();
        km.mouse_side2_click(ButtonState::Pressed).unwrap();
        km.mouse_left_click(ButtonState::Released).unwrap();
        let buttons: Vec<u8> = rec.take().iter().map(|r| mouse(r).0).collect();
        assert_eq!(buttons, [0x01, 0x05, 0x07, 0x0F, 0x1F, 0x1E]);

        // Moving keeps held buttons held and sends the delta once.
        km.mouse_move([3, -4]).unwrap();
        km.mouse_wheel(MwheelState::Up(2)).unwrap();
        let reports = rec.take();
        assert_eq!(mouse(&reports[0]), (0x1E, 3, -4, 0));
        assert_eq!(mouse(&reports[1]), (0x1E, 0, 0, 2));
    }

    #[test]
    fn large_moves_and_scrolls_are_split() {
        let (mut km, rec) = device();
        km.mouse_move([70_000, -5]).unwrap();
        let moves: Vec<_> = rec.take().iter().map(mouse).collect();
        assert_eq!(
            moves,
            [(0, 32767, -5, 0), (0, 32767, 0, 0), (0, 4466, 0, 0)]
        );

        km.mouse_wheel(MwheelState::Down(200)).unwrap();
        let wheel: Vec<i8> = rec.take().iter().map(|r| mouse(r).3).collect();
        assert_eq!(wheel, [-127, -73]);

        km.mouse_move([0, 0]).unwrap();
        assert_eq!(rec.take().len(), 1);
    }

    #[test]
    fn keyboard_reports_hold_keys_and_modifiers() {
        let (mut km, rec) = device();
        km.keyboard_keydown(KeyboardKey::KEY_LEFTCONTROL).unwrap();
        km.keyboard_keydown(KeyboardKey::KEY_C).unwrap();
        km.keyboard_keyup(KeyboardKey::KEY_C).unwrap();
        km.keyboard_keyup(KeyboardKey::KEY_LEFTCONTROL).unwrap();
        let reports = rec.take();
        let kb: Vec<(u8, u8)> = reports
            .iter()
            .map(|r| {
                assert_eq!(&r[1..5], &[0xBB, 0x02, 0x0C, 0x01], "not a keyboard report");
                (r[5], r[6])
            })
            .collect();
        assert_eq!(kb, [(0x01, 0x00), (0x01, 0x06), (0x01, 0x00), (0x00, 0x00)]);

        let err = km.keyboard_keydown(KeyboardKey::KEY_NONE).unwrap_err();
        assert_eq!(err.0.kind(), io::ErrorKind::InvalidInput);
        assert!(rec.take().is_empty());
    }

    #[test]
    fn write_errors_are_returned() {
        struct Broken;
        impl ReportWriter for Broken {
            fn write_report(&mut self, _: &Report) -> io::Result<()> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "unplugged"))
            }
        }
        let mut km = KMBoxA::with_writer(Box::new(Broken), Duration::ZERO);
        let err = km.mouse_move([1, 1]).unwrap_err();
        assert_eq!(err.0.kind(), io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<KMBoxA>();
    }
}
