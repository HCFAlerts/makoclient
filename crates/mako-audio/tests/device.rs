#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use mako_assets::MinecraftDir;
use mako_audio::{Audio, Category, Listener, Volumes};

#[test]
#[ignore]
fn plays_quiet_sounds_on_the_default_device() {
    let store = MinecraftDir::locate().unwrap().asset_store("1.8").unwrap();
    let volumes = Arc::new(Volumes::default());
    volumes.set(Category::Master, 0.15);
    let audio = Audio::start(store, volumes);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !audio.is_active() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(audio.is_active(), "no audio output device");
    audio.set_listener(Listener::default());
    audio.play("random.click", None, 1.0, 1.0);
    std::thread::sleep(Duration::from_millis(300));
    audio.play("step.grass", Some([-3.0, 0.0, 1.0]), 1.0, 1.0);
    std::thread::sleep(Duration::from_millis(300));
    audio.play("step.grass", Some([3.0, 0.0, 1.0]), 1.0, 1.0);
    std::thread::sleep(Duration::from_millis(600));
}
