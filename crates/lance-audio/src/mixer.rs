use crate::aac::AacEncoder;
use crate::com::{waitAny, ComApartment, OwnedHandle};
use crate::{packetPts, AudioPacket, LevelSink, PacketSink, Shared};
use anyhow::Result;
use lance_ipc::time::nowHns;
use lance_ipc::TrackLevel;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use windows::Win32::System::Threading::{
    CreateWaitableTimerExW, GetCurrentThread, SetThreadPriority, SetWaitableTimer, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, THREAD_PRIORITY_ABOVE_NORMAL, TIMER_ALL_ACCESS,
};
use windows_core::PCWSTR;

pub const blockFrames: usize = 480;
pub const blockHns: i64 = 100_000;
pub const latencyHns: i64 = 800_000;
const levelBlocks: u64 = 5;
const floorDb: f32 = -100.0;

struct TrackState {
    encoder: AacEncoder,
    packets: u64,
    peak: f32,
    sumSq: f64,
    count: usize,
}

pub struct MixerConfig {
    pub shared: Arc<Shared>,
    pub t0: i64,
    pub startHns: i64,
    pub bitrateKbps: u32,
    pub onPacket: PacketSink,
    pub onLevels: LevelSink,
}

fn toDb(v: f64) -> f32 {
    if v <= 0.0 { floorDb } else { ((20.0 * v.log10()) as f32).max(floorDb) }
}

fn emit(onPacket: &PacketSink, track: usize, startHns: i64, packets: &mut u64, data: &[u8]) {
    let k = *packets;
    *packets += 1;
    let pts = packetPts(startHns, k);
    onPacket(AudioPacket { track, data: data.to_vec(), ptsHns: pts, durationHns: packetPts(startHns, k + 1) - pts });
}

pub fn runMixer(cfg: MixerConfig, ready: Sender<Result<Vec<u8>>>) {
    let _com = ComApartment::mta();
    unsafe { _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
    let shared = cfg.shared;
    let mut tracks = Vec::with_capacity(shared.tracks.len());
    for _ in 0..shared.tracks.len() {
        match AacEncoder::new(cfg.bitrateKbps) {
            Ok(encoder) => tracks.push(TrackState { encoder, packets: 0, peak: 0.0, sumSq: 0.0, count: 0 }),
            Err(e) => {
                _ = ready.send(Err(e));
                return;
            }
        }
    }
    let asc = match tracks.first() {
        Some(t) => t.encoder.codecPrivate(),
        None => match AacEncoder::new(cfg.bitrateKbps) {
            Ok(e) => e.codecPrivate(),
            Err(e) => {
                _ = ready.send(Err(e));
                return;
            }
        },
    };
    _ = ready.send(Ok(asc));
    let timer = unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) }
        .or_else(|_| unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), 0, TIMER_ALL_ACCESS.0) })
        .ok()
        .map(OwnedHandle);
    let mut mix = vec![0f32; blockFrames * 2];
    let mut pcm = vec![0i16; blockFrames * 2];
    let mut k = 0u64;
    let onPacket = &cfg.onPacket;
    let startHns = cfg.startHns;
    while !shared.stop.load(Ordering::SeqCst) {
        let now = nowHns();
        while cfg.t0 + (k as i64 + 1) * blockHns + latencyHns <= now && !shared.stop.load(Ordering::Relaxed) {
            let blockStart = cfg.t0 + k as i64 * blockHns;
            for (ti, track) in shared.tracks.iter().enumerate() {
                mix.fill(0.0);
                {
                    let mut list = track.sources.lock();
                    list.retain(|s| !(s.finished.load(Ordering::Relaxed) && now - s.finishedHns.load(Ordering::Relaxed) > 2 * latencyHns));
                    for s in list.iter() {
                        s.fifo.lock().render(blockStart, &mut mix, s.gain);
                    }
                }
                let st = &mut tracks[ti];
                let mut peak = st.peak;
                let mut sumSq = 0f64;
                for (o, &v) in pcm.iter_mut().zip(mix.iter()) {
                    let c = v.clamp(-1.0, 1.0);
                    peak = peak.max(c.abs());
                    sumSq += (c * c) as f64;
                    *o = (c * 32767.0).round() as i16;
                }
                st.peak = peak;
                st.sumSq += sumSq;
                st.count += pcm.len();
                let packets = &mut st.packets;
                if let Err(e) = st.encoder.encode(&pcm, &mut |data| emit(onPacket, ti, startHns, packets, data)) {
                    log::error!("aac encode track {ti}: {e:#}");
                }
            }
            k += 1;
            if k.is_multiple_of(levelBlocks) {
                let levels = shared
                    .tracks
                    .iter()
                    .zip(tracks.iter_mut())
                    .map(|(t, st)| {
                        let rms = if st.count > 0 { (st.sumSq / st.count as f64).sqrt() } else { 0.0 };
                        let level = TrackLevel { trackId: t.id.clone(), peakDb: toDb(st.peak as f64), rmsDb: toDb(rms) };
                        st.peak = 0.0;
                        st.sumSq = 0.0;
                        st.count = 0;
                        level
                    })
                    .collect();
                (cfg.onLevels)(levels);
            }
        }
        let deadline = cfg.t0 + (k as i64 + 1) * blockHns + latencyHns;
        let wait = (deadline - nowHns()).max(0);
        match &timer {
            Some(t) => {
                let due = -wait.max(1);
                unsafe { _ = SetWaitableTimer(t.0, &due, 0, None, None, false) };
                waitAny(&[t.0, shared.stopEvent.handle()], 1000);
            }
            None => {
                waitAny(&[shared.stopEvent.handle()], ((wait + 9_999) / 10_000) as u32);
            }
        }
    }
    for (ti, st) in tracks.iter_mut().enumerate() {
        let packets = &mut st.packets;
        if let Err(e) = st.encoder.finish(&mut |data| emit(onPacket, ti, startHns, packets, data)) {
            log::warn!("aac drain track {ti}: {e:#}");
        }
    }
}
