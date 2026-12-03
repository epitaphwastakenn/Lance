use lance_mkv::*;
use std::io::{Seek, SeekFrom, Write};
use std::time::Instant;

struct NullSink {
    pos: u64,
    len: u64
}

impl Write for NullSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.pos += buf.len() as u64;
        self.len = self.len.max(self.pos);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Seek for NullSink {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.pos = match to {
            SeekFrom::Start(p) => p,
            SeekFrom::End(d) => (self.len as i64 + d) as u64,
            SeekFrom::Current(d) => (self.pos as i64 + d) as u64
        };
        Ok(self.pos)
    }
}

const sps: [u8; 31] = [0, 0, 0, 1, 0x67, 0x64, 0x00, 0x28, 0xAC, 0xD9, 0x40, 0x78, 0x02, 0x27, 0xE5, 0xC0, 0x44, 0x00, 0x00, 0x03, 0x00, 0x04, 0x00, 0x00, 0x03, 0x00, 0xF0, 0x3C, 0x60, 0xC6, 0x58];

fn tracks() -> Vec<TrackSpec> {
    let mut seq = sps.to_vec();
    seq.extend_from_slice(&[0, 0, 0, 1, 0x68, 0xEB, 0xE3, 0xCB, 0x22, 0xC0]);
    let mut t = vec![TrackSpec::Video(VideoTrackSpec { codec: VideoCodecId::H264, width: 2560, height: 1440, sequenceHeader: seq, name: "Tela".into(), fps: 60.0 })];
    for name in ["Jogo", "Microfone"] {
        t.push(TrackSpec::Audio(AudioTrackSpec { codec: AudioCodecId::Aac, sampleRate: 48_000, channels: 2, codecPrivate: vec![0x11, 0x90], name: name.into(), isDefault: name == "Jogo" }));
    }
    t
}

fn feed<W: Write + Seek>(w: &mut MkvWriter<W>, seconds: i64) -> (usize, u64) {
    let mut key = vec![0xABu8; 400_000];
    key[..5].copy_from_slice(&[0, 0, 0, 1, 0x65]);
    let mut delta = vec![0xABu8; 100_000];
    delta[..5].copy_from_slice(&[0, 0, 0, 1, 0x41]);
    let aac = vec![0x21u8; 768];
    let videoFrames = seconds * 60;
    let audioStep = 1024 * 10_000_000 / 48_000;
    let mut nextAudio = 0i64;
    let mut count = 0;
    let mut bytes = 0u64;
    for i in 0..videoFrames {
        let pts = i * 10_000_000 / 60;
        let isKey = i % 60 == 0;
        let data = if isKey { &key } else { &delta };
        w.writeFrame(0, pts, isKey, data).unwrap();
        count += 1;
        bytes += data.len() as u64;
        while nextAudio + 2_000_000 <= pts {
            w.writeFrame(1, nextAudio, true, &aac).unwrap();
            w.writeFrame(2, nextAudio, true, &aac).unwrap();
            nextAudio += audioStep;
            count += 2;
            bytes += 2 * aac.len() as u64;
        }
    }
    (count, bytes)
}

#[test]
#[ignore]
fn muxThroughput() {
    let mut w = MkvWriter::new(NullSink { pos: 0, len: 0 }, tracks(), "bench").unwrap();
    let start = Instant::now();
    let (count, bytes) = feed(&mut w, 600);
    let sink = w.finish().unwrap();
    let elapsed = start.elapsed().as_secs_f64();
    println!("null sink: {count} packets, {:.1} MB in {:.3} s -> {:.2} us/packet, {:.0} MB/s, file {} bytes", bytes as f64 / 1e6, elapsed, elapsed * 1e6 / count as f64, bytes as f64 / 1e6 / elapsed, sink.len);
    let dir = std::env::var_os("LANCE_MKV_OUT").map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("lance-mkv"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("throughput_tmp.mkv");
    let mut w = MkvWriter::create(&path, tracks(), "bench").unwrap();
    let start = Instant::now();
    let (count, bytes) = feed(&mut w, 60);
    w.finish().unwrap();
    let elapsed = start.elapsed().as_secs_f64();
    println!("file: {count} packets, {:.1} MB in {:.3} s -> {:.2} us/packet, {:.0} MB/s", bytes as f64 / 1e6, elapsed, elapsed * 1e6 / count as f64, bytes as f64 / 1e6 / elapsed);
    std::fs::remove_file(&path).unwrap();
}
