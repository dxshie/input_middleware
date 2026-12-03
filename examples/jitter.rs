//! Randomly jitters the mouse through a KMBox Net.
//!
//! `KMBOX_UUID=4E5C5A9B cargo run --example jitter` (optionally `KMBOX_IP`, `KMBOX_PORT`).

use std::time::Duration;

use input_middleware::devices::kmbox_net::{KMBoxNet, KMBoxNetConfig};
use rand::{thread_rng, Rng};
use simple_logger::SimpleLogger;

fn main() {
    SimpleLogger::new()
        .with_level(log::LevelFilter::Info)
        .init()
        .unwrap();

    let Ok(uuid) = std::env::var("KMBOX_UUID") else {
        log::error!("set KMBOX_UUID to the UUID shown on the box");
        return;
    };
    let mut config = KMBoxNetConfig::default_with_uuid(&uuid);
    if let Ok(ip) = std::env::var("KMBOX_IP") {
        config.ip = ip;
    }
    if let Some(port) = std::env::var("KMBOX_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
    {
        config.port = port;
    }

    let mut km = match KMBoxNet::new(config) {
        Ok(km) => km,
        Err(e) => return log::error!("Failed to connect to KMBox Net: {e}"),
    };
    let mut rng = thread_rng();
    loop {
        std::thread::sleep(Duration::from_millis(rng.gen_range(100..500)));
        let x = rng.gen_range(-2..=2);
        let y = rng.gen_range(-2..=2);
        match km.mouse_move([x, y]) {
            Ok(()) => log::info!("Mouse moved by x: {x}, y: {y}"),
            Err(e) => log::warn!("Mouse move failed: {e}"),
        }
    }
}
