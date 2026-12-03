use crate::hub::{AudioInfo, Hub};
use crate::ipcserver::EventBus;
use anyhow::Result;
use lance_audio::{AudioEngine, AudioEngineSettings, AudioPacket};
use lance_ipc::{AudioConfig, AudioSource, Levels, TrackConfig, TrackLevel, TrackStatus, events};
use lance_mkv::{AudioCodecId, AudioTrackSpec};
use std::sync::Arc;

pub const processLoopbackOffsetHns: i64 = 0;

pub fn trackOffset(track: &TrackConfig) -> i64 {
    let process = !track.sources.is_empty() && track.sources.iter().all(|s| matches!(s, AudioSource::App { .. } | AudioSource::OtherApps { .. }));
    if process { processLoopbackOffsetHns } else { 0 }
}

pub struct AudioPipe {
    engine: Option<AudioEngine>,
    pub generation: u64,
    hub: Arc<Hub>,
}

impl AudioPipe {
    pub fn start(audio: &AudioConfig, hub: Arc<Hub>, bus: EventBus) -> Result<Self> {
        let generation = crate::video::newGen();
        let settings = AudioEngineSettings { tracks: audio.tracks.clone(), sampleRate: audio.sampleRate, bitrateKbps: audio.bitrateKbps };
        let h = hub.clone();
        let onPacket = Box::new(move |p: AudioPacket| h.state.lock().pushAudio(generation, p.track, p.ptsHns, p.durationHns, &p.data));
        let onLevels = Box::new(move |tracks: Vec<TrackLevel>| {
            if bus.wants(events::levels) {
                bus.emit(events::levels, &Levels { tracks });
            }
        });
        let engine = AudioEngine::start(settings, onPacket, onLevels)?;
        let codecPrivate = engine.codecPrivate();
        let specs = audio.tracks.iter().enumerate().map(|(i, t)| AudioTrackSpec { codec: AudioCodecId::Aac, sampleRate: lance_audio::sampleRate, channels: lance_audio::channels, codecPrivate: codecPrivate.clone(), name: t.name.clone(), isDefault: i == 0 }).collect();
        let ids = audio.tracks.iter().map(|t| t.id.clone()).collect();
        let offsets = audio.tracks.iter().map(trackOffset).collect();
        hub.state.lock().setAudio(Some(AudioInfo { generation, specs, ids, offsets }));
        log::info!("áudio: {} faixa(s), {} kbps", audio.tracks.len(), engine.bitrateKbps());
        Ok(Self { engine: Some(engine), generation, hub })
    }

    pub fn trackStatus(&self) -> Vec<TrackStatus> {
        self.engine.as_ref().map(|e| e.trackStatus()).unwrap_or_default()
    }
}

impl Drop for AudioPipe {
    fn drop(&mut self) {
        if let Some(e) = self.engine.take() {
            e.stop();
        }
        let mut h = self.hub.state.lock();
        if h.audio.as_ref().is_some_and(|a| a.generation == self.generation) {
            h.setAudio(None);
        }
    }
}
