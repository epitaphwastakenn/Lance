use lance_core::config::{ConfigStore, DefaultDirs};
use lance_core::engine::Engine;
use lance_core::ipcserver::{ApiHandler, EventBus};
use lance_core::sounds::Sounds;
use lance_ipc::{AudioSource, TrackConfig};
use std::sync::Arc;
use std::time::Duration;

#[test]
#[ignore]
fn recordingsWithoutTheBufferSurviveRepeats() {
    let dir = lance_core::util::testDir("rec-repeat");
    lance_core::logging::init(&dir.join("core.log"));
    let store = ConfigStore { path: dir.join("config.json"), dirs: DefaultDirs { clips: dir.join("clips"), recordings: dir.join("rec"), buffer: dir.join("buffer") } };
    let mut config = store.loadOrDefault();
    config.buffer.enabled = false;
    config.voice.enabled = false;
    config.video.monitorId = std::env::var("LANCE_TEST_MONITOR").unwrap_or_else(|_| r"\\.\DISPLAY2".into());
    config.audio.tracks = vec![TrackConfig { id: "a1".into(), name: "Track 1".into(), sources: vec![AudioSource::SystemOutput { deviceId: None, gain: 1.0 }] }];
    let engine = Engine::new(store, config, EventBus::new(), Arc::new(Sounds::new(0.0, false)));
    engine.start();
    for round in 0..3 {
        let started = engine.startRecording();
        assert!(started.is_ok(), "round {round}: {started:?}");
        std::thread::sleep(Duration::from_millis(1500));
        let saved = engine.stopRecording();
        assert!(saved.is_ok(), "round {round}: {saved:?}");
        std::thread::sleep(Duration::from_millis(700));
    }
    let files = std::fs::read_dir(dir.join("rec")).map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "mkv")).count()).unwrap_or(0);
    assert_eq!(files, 3);
    engine.stop();
    let _ = std::fs::remove_dir_all(&dir);
}
