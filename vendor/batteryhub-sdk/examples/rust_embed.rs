// Example: Embedding `batteryhub-core` in another Rust application.
// Add to your Cargo.toml:
//   batteryhub-core = { path = "../batteryhub-rs/crates/batteryhub-core" }

use batteryhub_core::{AppConfig, BatteryMonitor, StorageMode};
use std::time::Duration;

fn main() {
    // 1. One-shot synchronous poll
    let devices = batteryhub_core::poll_devices();
    println!("Found {} wireless device(s):", devices.len());
    for dev in &devices {
        println!(
            "  - {} ({:?} via {}): {:?}% (charging={})",
            dev.name,
            dev.kind,
            dev.via,
            dev.effective_percent(),
            dev.charging
        );
    }

    // 2. Background service with reactive callback
    let monitor = BatteryMonitor::new(StorageMode::detect(true), AppConfig::default(), false);
    monitor.on_update(|snapshot, alerts| {
        println!("[update {}] {} devices", snapshot.updated, snapshot.devices.len());
        for a in alerts {
            println!("  ALERT {:?}: {} ({}%)", a.kind, a.device_name, a.percent);
        }
    });
    monitor.start();
    std::thread::sleep(Duration::from_secs(2));
    monitor.stop();
}
