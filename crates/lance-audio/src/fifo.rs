use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};

pub const outRate: f64 = 48_000.0;
pub const taps: usize = 24;
pub const halfTaps: usize = taps / 2;
const phases: usize = 256;
const hardHns: i64 = 50_000;
const alignHns: i64 = 10;
const anchorJumpHns: i64 = 200_000;
const anchorSmooth: f64 = 0.1;
const looseSmooth: f64 = 0.02;
const looseJumpHns: i64 = 2_000_000;
const errSmooth: f64 = 0.2;
const gainP: f64 = 0.5;
const maxAdjust: f64 = 0.002;
const maxAnchors: usize = 1024;
const hnsPerSecond: f64 = 10_000_000.0;

pub struct SincTable {
    coeffs: Vec<f32>,
}

impl SincTable {
    pub fn new(cutoff: f64, beta: f64) -> Self {
        let mut coeffs = vec![0f32; (phases + 1) * taps];
        let i0Beta = besselI0(beta);
        let half = halfTaps as f64;
        let mut row = [0f64; taps];
        for ph in 0..=phases {
            let frac = ph as f64 / phases as f64;
            let mut sum = 0.0;
            for (k, c) in row.iter_mut().enumerate() {
                let x = (k as f64 - (half - 1.0)) - frac;
                let u = (1.0 - (x / half).powi(2)).max(0.0);
                let w = besselI0(beta * u.sqrt()) / i0Beta;
                let arg = std::f64::consts::PI * cutoff * x;
                let s = if arg.abs() < 1e-12 { 1.0 } else { arg.sin() / arg };
                *c = cutoff * s * w;
                sum += *c;
            }
            for (k, c) in row.iter().enumerate() {
                coeffs[ph * taps + k] = (c / sum) as f32;
            }
        }
        Self { coeffs }
    }

    pub fn forRatio(nominalRatio: f64) -> Arc<SincTable> {
        static unity: OnceLock<Arc<SincTable>> = OnceLock::new();
        if nominalRatio <= 1.0 {
            unity.get_or_init(|| Arc::new(SincTable::new(0.94, 8.0))).clone()
        } else {
            Arc::new(SincTable::new(0.94 / nominalRatio, 8.0))
        }
    }
}

fn besselI0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let q = x * x / 4.0;
    for k in 1..64 {
        term *= q / ((k * k) as f64);
        sum += term;
        if term < sum * 1e-16 {
            break;
        }
    }
    sum
}

#[derive(Clone, Copy, Debug)]
struct Anchor {
    abs: u64,
    hns: i64,
    jump: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FifoStats {
    pub overflows: u64,
    pub leads: u64,
    pub seeks: u64,
    pub jumps: u64,
    pub lastErrHns: f64,
    pub bufferedFrames: usize,
}

pub struct SourceFifo {
    data: Vec<f32>,
    capFrames: usize,
    baseAbs: u64,
    head: usize,
    frac: f64,
    end: usize,
    anchors: VecDeque<Anchor>,
    inRate: f64,
    nominalRatio: f64,
    errFilt: f64,
    table: Arc<SincTable>,
    stats: FifoStats,
    nonZeroEnd: u64,
    locked: bool,
    lockAbs: u64,
}

impl SourceFifo {
    pub fn new(inRate: u32) -> Self {
        let capFrames = (inRate.max(48_000) as usize).max(4096);
        let nominalRatio = inRate as f64 / outRate;
        Self {
            data: vec![0f32; capFrames * 2],
            capFrames,
            baseAbs: 0,
            head: halfTaps,
            frac: 0.0,
            end: halfTaps,
            anchors: VecDeque::with_capacity(maxAnchors),
            inRate: inRate as f64,
            nominalRatio,
            errFilt: 0.0,
            table: SincTable::forRatio(nominalRatio),
            stats: FifoStats::default(),
            nonZeroEnd: 0,
            locked: false,
            lockAbs: u64::MAX,
        }
    }

    pub fn inRate(&self) -> u32 {
        self.inRate as u32
    }

    pub fn stats(&self) -> FifoStats {
        let mut s = self.stats;
        s.bufferedFrames = self.end.saturating_sub(self.head);
        s
    }

    pub fn push(&mut self, frames: usize, hns: i64, discontinuity: bool, timestampError: bool, fill: &mut dyn FnMut(usize, &mut [f32])) {
        let chunk = self.capFrames / 4;
        let mut done = 0;
        let mut first = true;
        while done < frames {
            let n = (frames - done).min(chunk);
            let t = hns + (done as f64 * hnsPerSecond / self.inRate) as i64;
            self.pushChunk(n, t, discontinuity && first, timestampError || !first);
            let start = self.end * 2;
            let region = &mut self.data[start..start + n * 2];
            fill(done, region);
            if let Some(last) = region.iter().rposition(|v| *v != 0.0) {
                self.nonZeroEnd = self.baseAbs + (self.end + last / 2 + 1) as u64;
            }
            self.end += n;
            done += n;
            first = false;
        }
    }

    pub fn pushSilence(&mut self, frames: usize, hns: i64, discontinuity: bool, timestampError: bool) {
        let chunk = self.capFrames / 4;
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(chunk);
            let t = hns + (done as f64 * hnsPerSecond / self.inRate) as i64;
            self.pushChunk(n, t, discontinuity && done == 0, timestampError || done > 0);
            let start = self.end * 2;
            self.data[start..start + n * 2].fill(0.0);
            self.end += n;
            done += n;
        }
    }

    fn pushChunk(&mut self, n: usize, hns: i64, discontinuity: bool, timestampError: bool) {
        self.ensureRoom(n);
        let abs = self.baseAbs + self.end as u64;
        let mut t = hns;
        let mut jump = true;
        let (alpha, limit) = if timestampError { (looseSmooth, looseJumpHns) } else { (anchorSmooth, anchorJumpHns) };
        if let Some(last) = self.anchors.back().copied() {
            let predicted = last.hns + ((abs - last.abs) as f64 * hnsPerSecond / self.inRate) as i64;
            let diff = hns - predicted;
            if !discontinuity && diff.abs() < limit {
                t = predicted + (diff as f64 * alpha) as i64;
                jump = false;
            }
        }
        if jump {
            self.stats.jumps += 1;
        }
        if self.anchors.len() >= maxAnchors {
            self.anchors.pop_front();
        }
        self.anchors.push_back(Anchor { abs, hns: t, jump });
    }

    fn ensureRoom(&mut self, n: usize) {
        if self.end + n <= self.capFrames {
            return;
        }
        self.compact();
        if self.end + n <= self.capFrames {
            return;
        }
        let need = self.end + n - self.capFrames;
        self.head = (self.head + need).min(self.end);
        self.frac = 0.0;
        self.errFilt = 0.0;
        self.locked = false;
        self.stats.overflows += 1;
        self.compact();
    }

    fn compact(&mut self) {
        let from = self.head.saturating_sub(halfTaps);
        if from == 0 {
            return;
        }
        self.data.copy_within(from * 2..self.end * 2, 0);
        self.baseAbs += from as u64;
        self.head -= from;
        self.end -= from;
    }

    fn headAbs(&self) -> u64 {
        self.baseAbs + self.head as u64
    }

    fn pruneAnchors(&mut self) {
        let h = self.headAbs();
        while self.anchors.len() >= 2 && self.anchors[1].abs <= h {
            self.anchors.pop_front();
        }
    }

    fn headTime(&self) -> i64 {
        let h = self.headAbs();
        let a = self.anchors[0];
        let offset = (h as i64 - a.abs as i64) as f64 + self.frac;
        a.hns + (offset * hnsPerSecond / self.inRate) as i64
    }

    fn ready(&self) -> bool {
        !self.anchors.is_empty() && self.end > self.head + halfTaps
    }

    fn nextJumpAbs(&self) -> u64 {
        let h = self.headAbs();
        self.anchors.iter().find(|a| a.jump && a.abs > h).map(|a| a.abs).unwrap_or(u64::MAX)
    }

    fn seek(&mut self, t: i64) -> bool {
        let headPos = self.headAbs() as f64 + self.frac;
        let maxPos = (self.baseAbs + (self.end - halfTaps - 1) as u64) as f64;
        let dataEnd = self.baseAbs + self.end as u64;
        let mut target = maxPos;
        for i in 0..self.anchors.len() {
            let a = self.anchors[i];
            let segEnd = if i + 1 < self.anchors.len() { self.anchors[i + 1].abs } else { dataEnd };
            if (segEnd as f64) <= headPos {
                continue;
            }
            let pos = a.abs as f64 + (t - a.hns) as f64 * self.inRate / hnsPerSecond;
            if pos < segEnd as f64 {
                target = pos.max(a.abs as f64);
                break;
            }
        }
        let target = target.min(maxPos);
        if target <= headPos + 1e-6 {
            return false;
        }
        let whole = target.floor();
        self.head = (whole as u64 - self.baseAbs) as usize;
        self.frac = target - whole;
        self.pruneAnchors();
        true
    }

    pub fn render(&mut self, blockStart: i64, out: &mut [f32], gain: f32) -> bool {
        let frames = out.len() / 2;
        let mut j = 0usize;
        let mut any = false;
        let mut first = true;
        let mut guard = 0;
        while j < frames && guard < 16 {
            guard += 1;
            self.pruneAnchors();
            if !self.ready() {
                break;
            }
            let a0 = self.anchors[0];
            if a0.jump && a0.abs != self.lockAbs {
                self.locked = false;
            }
            let limit = if self.locked { hardHns } else { alignHns };
            let at = blockStart + (j as f64 * hnsPerSecond / outRate) as i64;
            let d = self.headTime() - at;
            if d < -limit {
                if self.locked {
                    self.stats.seeks += 1;
                }
                self.errFilt = 0.0;
                if !self.seek(at) {
                    break;
                }
                continue;
            }
            if d > limit {
                self.stats.leads += 1;
                self.errFilt = 0.0;
                let lead = d as f64 * outRate / hnsPerSecond;
                j += if self.locked { lead.round() } else { lead.ceil() } as usize;
                first = false;
                continue;
            }
            if !self.locked {
                self.locked = true;
                self.lockAbs = self.anchors[0].abs;
                self.errFilt = 0.0;
            }
            if first {
                self.errFilt += errSmooth * (d as f64 - self.errFilt);
                self.stats.lastErrHns = self.errFilt;
                first = false;
            }
            let adjust = (self.errFilt / hnsPerSecond * gainP).clamp(-maxAdjust, maxAdjust);
            let ratio = self.nominalRatio * (1.0 - adjust);
            let produced = self.resample(&mut out[j * 2..], ratio, gain);
            if produced == 0 {
                break;
            }
            any = true;
            j += produced;
        }
        any
    }

    fn resample(&mut self, out: &mut [f32], ratio: f64, gain: f32) -> usize {
        let frames = out.len() / 2;
        let limitAbs = self.nextJumpAbs();
        let byData = self.end - halfTaps - 1 - self.head;
        let byJump = if limitAbs == u64::MAX { usize::MAX } else { (limitAbs - self.headAbs()) as usize - 1 };
        let maxI = byData.min(byJump);
        let coeffs = &self.table.coeffs[..];
        let data = &self.data[..];
        let baseFrame = self.head + 1 - halfTaps;
        let mut p = self.frac;
        let mut j = 0usize;
        if self.baseAbs + baseFrame as u64 >= self.nonZeroEnd {
            while j < frames && (p as usize) <= maxI {
                p += ratio;
                j += 1;
            }
        }
        while j < frames {
            let i = p as usize;
            if i > maxI {
                break;
            }
            let f = (p - i as f64) * phases as f64;
            let ph = (f as usize).min(phases - 1);
            let w = (f - ph as f64) as f32;
            let c0 = &coeffs[ph * taps..ph * taps + taps];
            let c1 = &coeffs[(ph + 1) * taps..(ph + 1) * taps + taps];
            let s = (baseFrame + i) * 2;
            let src = &data[s..s + taps * 2];
            let mut l = 0f32;
            let mut r = 0f32;
            for k in 0..taps {
                let c = c0[k] + w * (c1[k] - c0[k]);
                l += c * src[2 * k];
                r += c * src[2 * k + 1];
            }
            out[2 * j] += gain * l;
            out[2 * j + 1] += gain * r;
            p += ratio;
            j += 1;
        }
        let whole = p.floor();
        if whole as usize > maxI + 1 {
            self.head += maxI + 1;
            self.frac = 0.0;
        } else {
            self.head += whole as usize;
            self.frac = p - whole;
        }
        j
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const block: usize = 480;
    const blockHns: i64 = 100_000;

    fn sine(n: u64, freq: f64, rate: f64) -> f32 {
        (0.5 * (2.0 * std::f64::consts::PI * freq * n as f64 / rate).sin()) as f32
    }

    fn feed(fifo: &mut SourceFifo, startN: u64, frames: usize, hns: i64, rate: f64) {
        fifo.push(frames, hns, false, false, &mut |off, d| {
            for f in 0..d.len() / 2 {
                let v = sine(startN + (off + f) as u64, 1000.0, rate);
                d[2 * f] = v;
                d[2 * f + 1] = v;
            }
        });
    }

    fn run(nominal: u32, trueRate: f64, seconds: usize, gapAt: Option<(usize, usize)>) -> (Vec<f32>, FifoStats) {
        let mut fifo = SourceFifo::new(nominal);
        let packet = 441usize;
        let mut n = 0u64;
        let mut out = Vec::new();
        let mut blockIdx = 0i64;
        let t0 = 1_000_000_000i64;
        let latency = 800_000i64;
        let totalPackets = (seconds as f64 * trueRate / packet as f64) as usize;
        for p in 0..totalPackets {
            let hns = t0 + (n as f64 * hnsPerSecond / trueRate) as i64;
            let skip = gapAt.map(|(a, b)| p >= a && p < b).unwrap_or(false);
            if !skip {
                feed(&mut fifo, n, packet, hns, trueRate);
            }
            n += packet as u64;
            let now = t0 + (n as f64 * hnsPerSecond / trueRate) as i64;
            while t0 + (blockIdx + 1) * blockHns + latency <= now {
                let mut buf = vec![0f32; block * 2];
                fifo.render(t0 + blockIdx * blockHns, &mut buf, 1.0);
                out.extend_from_slice(&buf);
                blockIdx += 1;
            }
        }
        (out, fifo.stats())
    }

    fn rmsRange(x: &[f32], from: usize, to: usize) -> f64 {
        let s: f64 = (from..to).map(|i| (x[2 * i] as f64).powi(2)).sum();
        (s / (to - from) as f64).sqrt()
    }

    #[test]
    fn steadyStreamPassesThroughAligned() {
        let (out, stats) = run(48_000, 48_000.0, 10, None);
        let n = out.len() / 2;
        assert!(n >= 48_000 * 9);
        let r = rmsRange(&out, 4800, n - 100);
        assert!((r - 0.5 / 2f64.sqrt()).abs() < 0.005, "rms {r}");
        let mut maxErr = 0f64;
        for i in 4800..n - 100 {
            let e = (out[2 * i] as f64 - sine(i as u64, 1000.0, 48_000.0) as f64).abs();
            maxErr = maxErr.max(e);
        }
        assert!(maxErr < 0.01, "max err {maxErr}");
        assert_eq!(stats.seeks, 0);
    }

    #[test]
    fn driftIsTrackedWithoutSeeks() {
        let rate = 48_000.0 * (1.0 + 150e-6);
        let (out, stats) = run(48_000, rate, 60, None);
        let n = out.len() / 2;
        assert_eq!(stats.seeks, 0, "{stats:?}");
        assert!(stats.leads <= 1, "{stats:?}");
        assert!(stats.lastErrHns.abs() < 5_000.0, "{stats:?}");
        let r = rmsRange(&out, n - 48_000, n - 100);
        assert!((r - 0.3535).abs() < 0.005, "rms {r}");
    }

    #[test]
    fn gapBecomesSilenceAtTheRightPlace() {
        let (out, stats) = run(48_000, 48_000.0, 6, Some((200, 300)));
        let gapStart = 200 * 441;
        let gapEnd = 300 * 441;
        assert!(rmsRange(&out, gapStart + 50, gapEnd - 50) < 1e-6);
        assert!(rmsRange(&out, gapStart - 1000, gapStart - 50) > 0.3);
        assert!(rmsRange(&out, gapEnd + 50, gapEnd + 1000) > 0.3);
        let mut maxErr = 0f64;
        for i in gapEnd + 50..gapEnd + 4000 {
            maxErr = maxErr.max((out[2 * i] as f64 - sine(i as u64, 1000.0, 48_000.0) as f64).abs());
        }
        assert!(maxErr < 0.02, "max err {maxErr} {stats:?}");
    }

    #[test]
    fn resamples44100() {
        let (out, _) = run(44_100, 44_100.0, 5, None);
        let n = out.len() / 2;
        let r = rmsRange(&out, 9600, n - 100);
        assert!((r - 0.3535).abs() < 0.005, "rms {r}");
        let mut maxErr = 0f64;
        for i in 9600..n - 100 {
            maxErr = maxErr.max((out[2 * i] as f64 - sine(i as u64, 1000.0, 48_000.0) as f64).abs());
        }
        assert!(maxErr < 0.01, "max err {maxErr}");
    }

    #[test]
    fn digitalSilenceFastPathIsExact() {
        let mut fifo = SourceFifo::new(48_000);
        let t0 = 10_000_000i64;
        let mut out = vec![0f32; 72_000 * 2];
        for k in 0..158usize {
            if k < 150 {
                let hns = t0 + k as i64 * blockHns;
                if (50..100).contains(&k) {
                    feed(&mut fifo, (k * 480) as u64, 480, hns, 48_000.0);
                } else {
                    fifo.pushSilence(480, hns, false, false);
                }
            }
            if k >= 8 {
                let b = k - 8;
                fifo.render(t0 + b as i64 * blockHns, &mut out[b * 960..(b + 1) * 960], 1.0);
            }
        }
        assert!(out[..2 * 23_900].iter().all(|v| *v == 0.0));
        let mut maxErr = 0f64;
        for i in 24_100..47_900 {
            maxErr = maxErr.max((out[2 * i] as f64 - sine(i as u64, 1000.0, 48_000.0) as f64).abs());
        }
        assert!(maxErr < 0.01, "max err {maxErr}");
        assert!(out[2 * 48_100..2 * 71_000].iter().all(|v| *v == 0.0));
    }

    #[test]
    fn jitteryArrivalStampsStayContinuous() {
        let trueRate = 48_000.0 * (1.0 - 80e-6);
        let mut fifo = SourceFifo::new(48_000);
        let t0 = 2_000_000_000i64;
        let mut seed = 7u32;
        let mut n = 0u64;
        let mut out = Vec::new();
        let mut blockIdx = 0i64;
        for _ in 0..(120.0 * trueRate / 480.0) as usize {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let jitter = (seed >> 8) as i64 % 40_000;
            let arrival = t0 + ((n + 480) as f64 * hnsPerSecond / trueRate) as i64 + jitter;
            let startN = n;
            fifo.push(480, arrival - 100_000, false, true, &mut |off, d| {
                for f in 0..d.len() / 2 {
                    let v = sine(startN + (off + f) as u64, 1000.0, trueRate);
                    d[2 * f] = v;
                    d[2 * f + 1] = v;
                }
            });
            n += 480;
            let now = t0 + (n as f64 * hnsPerSecond / trueRate) as i64;
            while t0 + (blockIdx + 1) * blockHns + 800_000 <= now {
                let mut buf = vec![0f32; block * 2];
                fifo.render(t0 + blockIdx * blockHns, &mut buf, 1.0);
                out.extend_from_slice(&buf);
                blockIdx += 1;
            }
        }
        let stats = fifo.stats();
        let frames = out.len() / 2;
        assert!(stats.seeks == 0 && stats.overflows == 0, "{stats:?}");
        let tail = &out[2 * (frames - 48_000 * 60)..];
        let zeros = tail.chunks_exact(2).filter(|c| c[0] == 0.0).count();
        assert!(zeros < 10, "zeros {zeros}");
        let r = rmsRange(&out, frames - 48_000, frames - 10);
        assert!((r - 0.3535).abs() < 0.005, "rms {r}");
    }

    #[test]
    fn renderCostPerSecondOfAudio() {
        let mut fifo = SourceFifo::new(48_000);
        let t0 = 1_000_000_000i64;
        let mut out = vec![0f32; block * 2];
        let mut busy = std::time::Duration::ZERO;
        for k in 0..1000usize {
            feed(&mut fifo, (k * 480) as u64, 480, t0 + k as i64 * blockHns, 48_000.0 * (1.0 + 50e-6));
            if k >= 8 {
                let start = std::time::Instant::now();
                fifo.render(t0 + (k - 8) as i64 * blockHns, &mut out, 1.0);
                busy += start.elapsed();
            }
        }
        println!("resampler: {:.3} ms of CPU per second of non-silent stereo audio", busy.as_secs_f64() * 1000.0 / (992.0 * 0.01));
    }

    #[test]
    fn smallStartOffsetIsAlignedWithoutPitchCorrection() {
        for offset in [-43_000i64, -1_234, 0, 777, 33_000, 49_000] {
            let mut fifo = SourceFifo::new(48_000);
            let t0 = 50_000_000i64;
            let mut out = vec![0f32; 480 * 2 * 40];
            for k in 0..40usize {
                feed(&mut fifo, (k * 480) as u64, 480, t0 + offset + k as i64 * blockHns, 48_000.0);
                if k >= 8 {
                    let b = k - 8;
                    fifo.render(t0 + b as i64 * blockHns, &mut out[b * 960..(b + 1) * 960], 1.0);
                }
            }
            let stats = fifo.stats();
            assert!(stats.lastErrHns.abs() < 300.0, "offset {offset}: {stats:?}");
            let shift = offset as f64 * 48_000.0 / hnsPerSecond;
            let mut maxErr = 0f64;
            for i in 4_000..14_000usize {
                let expected = (0.5 * (2.0 * std::f64::consts::PI * 1000.0 * (i as f64 - shift) / 48_000.0).sin()) as f32;
                maxErr = maxErr.max((out[2 * i] - expected).abs() as f64);
            }
            assert!(maxErr < 0.02, "offset {offset}: max err {maxErr} {stats:?}");
        }
    }

    #[test]
    fn leadingOffsetIsExact() {
        let mut fifo = SourceFifo::new(48_000);
        let t0 = 5_000_000i64;
        feed(&mut fifo, 0, 4800, t0 + 300_000, 48_000.0);
        let mut out = vec![0f32; 1920 * 4];
        for b in 0..4 {
            fifo.render(t0 + b as i64 * 200_000, &mut out[b * 1920..(b + 1) * 1920], 1.0);
        }
        let firstNonZero = (0..out.len() / 2).find(|&i| out[2 * i].abs() > 1e-4).unwrap();
        assert!((1440..=1442).contains(&firstNonZero), "first {firstNonZero}");
    }
}
