//! Devices without async support are rejected with their config handed back.
#![cfg(feature = "tokio")]

use input_middleware::{
    async_device::{AsyncInputMiddleware, AsyncInputMiddlewareConnectionError},
    InputDevice,
};

#[cfg(feature = "syscall")]
#[tokio::test]
async fn syscall_is_unsupported() {
    use input_middleware::devices::syscall::SysCallConfig;

    let err = AsyncInputMiddleware::new(InputDevice::SysCall(SysCallConfig::default()))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("SysCall"), "{err}");
    assert!(matches!(
        err,
        AsyncInputMiddlewareConnectionError::Unsupported(InputDevice::SysCall(_))
    ));
}

#[cfg(feature = "kmbox_a")]
#[tokio::test]
async fn kmbox_a_is_unsupported_and_config_can_be_used_on_a_thread() {
    use input_middleware::{devices::kmbox_a::KMBoxAConfig, InputMiddleware};

    let config = KMBoxAConfig::new(0xFFFF, 0xFFFE);
    let Err(AsyncInputMiddlewareConnectionError::Unsupported(device)) =
        AsyncInputMiddleware::new(InputDevice::KMBoxA(config)).await
    else {
        panic!("KMBox A must be rejected as unsupported");
    };
    assert_eq!(device.name(), "KMBox A");

    // The returned config opens the blocking device on a dedicated thread. No box with this
    // VID/PID exists, so it fails with NotFound, which shows the config made it through.
    let result = std::thread::spawn(move || InputMiddleware::new(device).map(|_| ()))
        .join()
        .unwrap();
    assert_eq!(result.unwrap_err().0.kind(), std::io::ErrorKind::NotFound);
}
