use lance_mkv::codec::{hevcNalType, h264NalType, nalUnits, parseObus};
use lance_mkv::*;
use std::path::{Path, PathBuf};
use std::process::Command;

const baseHns: i64 = 987_654_321_000;

fn repoRoot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn ffmpegBin(name: &str) -> PathBuf {
    repoRoot().join("third_party").join("ffmpeg").join("bin").join(format!("{name}.exe"))
}

fn outDir() -> PathBuf {
    let dir = std::env::var_os("LANCE_MKV_OUT").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("lance-mkv"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(bin: &str, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(ffmpegBin(bin)).args(args).output().expect("run ffmpeg");
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn sample(file: &str, args: &[&str]) -> Vec<u8> {
    static generating: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = generating.lock().unwrap_or_else(|e| e.into_inner());
    let path = outDir().join(file);
    if !path.exists() {
        let mut all: Vec<&str> = vec!["-hide_banner", "-v", "error", "-y"];
        all.extend_from_slice(args);
        let p = path.to_string_lossy().into_owned();
        all.push(&p);
        let (ok, _, err) = run("ffmpeg", &all);
        assert!(ok, "ffmpeg failed generating {file}: {err}");
    }
    std::fs::read(&path).unwrap()
}

fn videoSample(codec: VideoCodecId) -> Vec<u8> {
    let src = ["-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=60", "-t", "4"];
    let (file, enc, fmt) = match codec {
        VideoCodecId::H264 => ("in.h264", "h264_nvenc", "h264"),
        VideoCodecId::Hevc => ("in.hevc", "hevc_nvenc", "hevc"),
        VideoCodecId::Av1 => ("in.obu", "av1_nvenc", "obu")
    };
    let mut args = src.to_vec();
    args.extend_from_slice(&["-c:v", enc, "-bf", "0", "-g", "60", "-f", fmt]);
    sample(file, &args)
}

struct Frame {
    pts: i64,
    key: bool,
    data: Vec<u8>
}

fn isVcl(codec: VideoCodecId, nal: &[u8]) -> bool {
    match codec {
        VideoCodecId::H264 => matches!(h264NalType(nal), 1 | 5),
        _ => hevcNalType(nal) < 32
    }
}

fn startsPicture(codec: VideoCodecId, nal: &[u8]) -> bool {
    match codec {
        VideoCodecId::H264 => nal.len() > 1 && nal[1] & 0x80 != 0,
        _ => nal.len() > 2 && nal[2] & 0x80 != 0
    }
}

fn isPrefixNal(codec: VideoCodecId, nal: &[u8]) -> bool {
    match codec {
        VideoCodecId::H264 => matches!(h264NalType(nal), 6..=9),
        _ => matches!(hevcNalType(nal), 32..=35 | 39)
    }
}

fn isKeyNal(codec: VideoCodecId, nal: &[u8]) -> bool {
    match codec {
        VideoCodecId::H264 => h264NalType(nal) == 5,
        _ => (16..=23).contains(&hevcNalType(nal))
    }
}

fn isParamSet(codec: VideoCodecId, nal: &[u8]) -> bool {
    match codec {
        VideoCodecId::H264 => matches!(h264NalType(nal), 7 | 8),
        _ => matches!(hevcNalType(nal), 32..=34)
    }
}

fn splitAnnexB(codec: VideoCodecId, data: &[u8], fps: f64) -> (Vec<u8>, Vec<Frame>) {
    let mut seq = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    let mut curHasVcl = false;
    let mut curKey = false;
    let flush = |cur: &mut Vec<u8>, key: bool, frames: &mut Vec<Frame>| {
        if !cur.is_empty() {
            let pts = baseHns + (frames.len() as f64 * 10_000_000.0 / fps).round() as i64;
            frames.push(Frame { pts, key, data: std::mem::take(cur) });
        }
    };
    for nal in nalUnits(data) {
        let vcl = isVcl(codec, nal);
        if curHasVcl && ((vcl && startsPicture(codec, nal)) || isPrefixNal(codec, nal)) {
            flush(&mut cur, curKey, &mut frames);
            curHasVcl = false;
            curKey = false;
        }
        if frames.is_empty() && isParamSet(codec, nal) {
            seq.extend_from_slice(&[0, 0, 0, 1]);
            seq.extend_from_slice(nal);
        }
        cur.extend_from_slice(if frames.len().is_multiple_of(2) { &[0, 0, 0, 1][..] } else { &[0, 0, 1][..] });
        cur.extend_from_slice(nal);
        curHasVcl |= vcl;
        curKey |= isKeyNal(codec, nal);
    }
    flush(&mut cur, curKey, &mut frames);
    (seq, frames)
}

fn splitObu(data: &[u8], fps: f64) -> (Vec<u8>, Vec<Frame>) {
    let mut seq = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut tuStart = None;
    let mut key = false;
    let mut obus = Vec::new();
    parseObus(data, |o| obus.push(o)).unwrap();
    for o in &obus {
        if o.obuType == 2 {
            if let Some(s) = tuStart {
                let pts = baseHns + (frames.len() as f64 * 10_000_000.0 / fps).round() as i64;
                frames.push(Frame { pts, key, data: data[s..o.start].to_vec() });
            }
            tuStart = Some(o.start);
            key = false;
        }
        if o.obuType == 1 && seq.is_empty() {
            seq = data[o.start..o.end].to_vec();
        }
        if (o.obuType == 6 || o.obuType == 3) && o.end > o.payloadStart {
            let b = data[o.payloadStart];
            if b & 0x80 == 0 && (b >> 5) & 3 == 0 {
                key = true;
            }
        }
    }
    if let Some(s) = tuStart {
        let pts = baseHns + (frames.len() as f64 * 10_000_000.0 / fps).round() as i64;
        frames.push(Frame { pts, key, data: data[s..].to_vec() });
    }
    (seq, frames)
}

struct AudioStream {
    spec: AudioTrackSpec,
    frames: Vec<Frame>,
    endHns: i64
}

fn adts(file: &str, freq: u32, rate: u32, name: &str) -> AudioStream {
    let src = format!("sine=frequency={freq}:sample_rate={rate}");
    let data = sample(file, &["-f", "lavfi", "-i", &src, "-t", "4", "-ac", "2", "-af", "volume=-30dB", "-c:a", "aac", "-b:a", "128k", "-f", "adts"]);
    let rates = [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350];
    let mut pos = 0;
    let mut frames = Vec::new();
    let mut asc = Vec::new();
    let mut sampleRate = 0;
    let mut channels = 0;
    while pos + 7 <= data.len() {
        let h = &data[pos..pos + 7];
        assert!(h[0] == 0xFF && h[1] & 0xF0 == 0xF0, "lost ADTS sync");
        let headerLen = if h[1] & 1 == 1 { 7 } else { 9 };
        let profile = (h[2] >> 6) & 3;
        let sfi = (h[2] >> 2) & 0xF;
        let ch = ((h[2] & 1) << 2) | (h[3] >> 6);
        let len = (((h[3] & 3) as usize) << 11) | ((h[4] as usize) << 3) | ((h[5] as usize) >> 5);
        if asc.is_empty() {
            let v = ((profile as u16 + 1) << 11) | ((sfi as u16) << 7) | ((ch as u16) << 3);
            asc = v.to_be_bytes().to_vec();
            sampleRate = rates[sfi as usize];
            channels = ch as u16;
        }
        let pts = baseHns + (frames.len() as i64 * 1024 * 10_000_000) / sampleRate as i64;
        frames.push(Frame { pts, key: true, data: data[pos + headerLen..pos + len].to_vec() });
        pos += len;
    }
    let endHns = (frames.len() as i64 * 1024 * 10_000_000) / sampleRate as i64;
    AudioStream { spec: AudioTrackSpec { codec: AudioCodecId::Aac, sampleRate, channels, codecPrivate: asc, name: name.into(), isDefault: false }, frames, endHns }
}

fn opusOgg(name: &str) -> AudioStream {
    let data = sample("in660.ogg", &["-f", "lavfi", "-i", "sine=frequency=660:sample_rate=48000", "-t", "4", "-ac", "2", "-af", "volume=-30dB", "-c:a", "libopus", "-b:a", "96k", "-f", "ogg"]);
    let mut packets: Vec<Vec<u8>> = Vec::new();
    let mut cur = Vec::new();
    let mut pos = 0;
    while pos + 27 <= data.len() {
        assert_eq!(&data[pos..pos + 4], b"OggS");
        let nseg = data[pos + 26] as usize;
        let table = &data[pos + 27..pos + 27 + nseg];
        let mut p = pos + 27 + nseg;
        for &lace in table {
            cur.extend_from_slice(&data[p..p + lace as usize]);
            p += lace as usize;
            if lace < 255 {
                packets.push(std::mem::take(&mut cur));
            }
        }
        pos = p;
    }
    let head = packets[0].clone();
    assert_eq!(&head[..8], b"OpusHead");
    let mut frames = Vec::new();
    let mut samples = 0i64;
    for pkt in &packets[2..] {
        let toc = pkt[0];
        let config = toc >> 3;
        let frameSize: i64 = if config < 12 { [480, 960, 1920, 2880][(config & 3) as usize] } else if config < 16 { [480, 960][(config & 1) as usize] } else { [120, 240, 480, 960][(config & 3) as usize] };
        let count = match toc & 3 { 0 => 1, 1 | 2 => 2, _ => (pkt[1] & 0x3F) as i64 };
        frames.push(Frame { pts: baseHns + samples * 10_000_000 / 48_000, key: true, data: pkt.clone() });
        samples += frameSize * count;
    }
    AudioStream { spec: AudioTrackSpec { codec: AudioCodecId::Opus, sampleRate: 48_000, channels: head[9] as u16, codecPrivate: head, name: name.into(), isDefault: false }, frames, endHns: samples * 10_000_000 / 48_000 }
}

struct Event {
    arrival: i64,
    track: usize,
    pts: i64,
    key: bool,
    index: usize
}

fn arrivalOrder(tracks: &[&[Frame]]) -> Vec<Event> {
    let mut events = Vec::new();
    for (t, frames) in tracks.iter().enumerate() {
        for (i, f) in frames.iter().enumerate() {
            let rel = f.pts - baseHns;
            let arrival = match t {
                0 => rel,
                1 => (rel / 4_000_000 + 1) * 4_000_000 + 2_500_000,
                2 => rel + 12_000_000,
                _ => rel - 3_000_000
            };
            events.push(Event { arrival, track: t, pts: f.pts, key: f.key, index: i });
        }
    }
    events.sort_by_key(|e| e.arrival);
    events
}

struct Expect {
    videoCodec: &'static str,
    audio: Vec<(&'static str, String, i64)>,
    videoFrames: usize,
    videoEnd: i64
}

fn muxCase(name: &str, codec: VideoCodecId, withOpus: bool, crashAfter: Option<usize>) -> (PathBuf, Expect) {
    let fps = 60.0;
    let raw = videoSample(codec);
    let (seq, video) = if codec == VideoCodecId::Av1 { splitObu(&raw, fps) } else { splitAnnexB(codec, &raw, fps) };
    assert_eq!(video.len(), 240, "unexpected video frame count");
    assert!(video[0].key && video[60].key && video[120].key, "keyframes not where expected");
    let mut audio = vec![adts("in440.aac", 440, 48_000, "Jogo"), adts("in1000_44k.aac", 1000, 44_100, "Microfone")];
    if withOpus {
        audio.push(opusOgg("Discord"));
    }
    audio[0].spec.isDefault = true;
    let mut specs = vec![TrackSpec::Video(VideoTrackSpec { codec, width: 1280, height: 720, sequenceHeader: seq, name: "Tela".into(), fps })];
    specs.extend(audio.iter().map(|a| TrackSpec::Audio(a.spec.clone())));
    let path = outDir().join(format!("{name}.mkv"));
    let mut writer = MkvWriter::create(&path, specs, &format!("Lance test {name}")).unwrap();
    let mut lists: Vec<&[Frame]> = vec![&video];
    lists.extend(audio.iter().map(|a| a.frames.as_slice()));
    let events = arrivalOrder(&lists);
    for (n, e) in events.iter().enumerate() {
        if crashAfter == Some(n) {
            drop(writer);
            let videoCodec = codecName(codec);
            return (path, Expect { videoCodec, audio: Vec::new(), videoFrames: 0, videoEnd: 0 });
        }
        writer.writeFrame(e.track, e.pts, e.key, &lists[e.track][e.index].data).unwrap();
    }
    writer.finish().unwrap();
    let audioExpect = audio.iter().map(|a| (if a.spec.codec == AudioCodecId::Aac { "aac" } else { "opus" }, a.spec.name.clone(), a.endHns)).collect();
    (path, Expect { videoCodec: codecName(codec), audio: audioExpect, videoFrames: video.len(), videoEnd: video.len() as i64 * 10_000_000 / 60 })
}

fn codecName(codec: VideoCodecId) -> &'static str {
    match codec {
        VideoCodecId::H264 => "h264",
        VideoCodecId::Hevc => "hevc",
        VideoCodecId::Av1 => "av1"
    }
}

fn parseTagDuration(s: &str) -> f64 {
    let parts: Vec<&str> = s.split(':').collect();
    parts[0].parse::<f64>().unwrap() * 3600.0 + parts[1].parse::<f64>().unwrap() * 60.0 + parts[2].parse::<f64>().unwrap()
}

fn readVint(d: &[u8], p: &mut usize) -> (u64, bool) {
    let len = d[*p].leading_zeros() as usize + 1;
    let mut v = (d[*p] as u64) & ((1u64 << (8 - len)) - 1);
    let mut allOnes = v == (1u64 << (8 - len)) - 1;
    for i in 1..len {
        allOnes &= d[*p + i] == 0xFF;
        v = (v << 8) | d[*p + i] as u64;
    }
    *p += len;
    (v, allOnes)
}

fn readId(d: &[u8], p: &mut usize) -> u32 {
    let len = d[*p].leading_zeros() as usize + 1;
    let mut v = 0u32;
    for i in 0..len {
        v = (v << 8) | d[*p + i] as u32;
    }
    *p += len;
    v
}

fn readUintAt(d: &[u8]) -> u64 {
    d.iter().fold(0, |a, b| (a << 8) | *b as u64)
}

fn children(d: &[u8], start: usize, end: usize) -> Vec<(u32, usize, usize, usize)> {
    let mut out = Vec::new();
    let mut p = start;
    while p < end {
        let elemStart = p;
        let id = readId(d, &mut p);
        let (size, _) = readVint(d, &mut p);
        out.push((id, elemStart, p, p + size as usize));
        p += size as usize;
    }
    out
}

fn verifyStructure(path: &Path, expectClusters: usize) {
    let d = std::fs::read(path).unwrap();
    let mut p = 0;
    assert_eq!(readId(&d, &mut p), 0x1A45DFA3);
    let (ebmlSize, _) = readVint(&d, &mut p);
    p += ebmlSize as usize;
    assert_eq!(readId(&d, &mut p), 0x18538067);
    let (segSize, unknown) = readVint(&d, &mut p);
    assert!(!unknown, "segment size not patched");
    let segStart = p;
    assert_eq!(segStart + segSize as usize, d.len(), "segment size mismatch");
    let top = children(&d, segStart, d.len());
    let ids: Vec<u32> = top.iter().map(|t| t.0).collect();
    assert_eq!(ids[0], 0x114D9B74);
    let clusters: Vec<_> = top.iter().filter(|t| t.0 == 0x1F43B675).collect();
    assert_eq!(clusters.len(), expectClusters, "cluster count");
    for c in &clusters {
        let kids = children(&d, c.2, c.3);
        assert_eq!(kids[0].0, 0xE7);
        let firstVideo = kids.iter().find(|k| k.0 == 0xA3 && d[k.2] == 0x81).expect("cluster without video");
        assert_eq!(d[firstVideo.2 + 3] & 0x80, 0x80, "cluster does not start with a video keyframe");
    }
    let seekHead = &top[0];
    let mut targets = Vec::new();
    for s in children(&d, seekHead.2, seekHead.3) {
        let kids = children(&d, s.2, s.3);
        let id = readUintAt(&d[kids[0].2..kids[0].3]) as u32;
        let pos = readUintAt(&d[kids[1].2..kids[1].3]) as usize;
        let mut q = segStart + pos;
        assert_eq!(readId(&d, &mut q), id, "seek entry points at wrong element");
        targets.push(id);
    }
    assert_eq!(targets, vec![0x1549A966, 0x1654AE6B, 0x1C53BB6B, 0x1254C367]);
    let cues = top.iter().find(|t| t.0 == 0x1C53BB6B).unwrap();
    let points = children(&d, cues.2, cues.3);
    assert_eq!(points.len(), expectClusters);
    for cp in points {
        let kids = children(&d, cp.2, cp.3);
        let tp = children(&d, kids[1].2, kids[1].3);
        let clusterPos = readUintAt(&d[tp[1].2..tp[1].3]) as usize;
        let rel = readUintAt(&d[tp[2].2..tp[2].3]) as usize;
        let mut q = segStart + clusterPos;
        assert_eq!(readId(&d, &mut q), 0x1F43B675);
        readVint(&d, &mut q);
        let mut b = q + rel;
        assert_eq!(readId(&d, &mut b), 0xA3);
        readVint(&d, &mut b);
        assert_eq!(d[b], 0x81);
        assert_eq!(d[b + 3] & 0x80, 0x80);
    }
}

fn probe(path: &Path) -> serde_json::Value {
    let p = path.to_string_lossy();
    let (ok, out, err) = run("ffprobe", &["-v", "error", "-show_streams", "-show_format", "-count_packets", "-of", "json", &p]);
    assert!(ok, "ffprobe failed: {err}");
    assert!(err.trim().is_empty(), "ffprobe reported errors: {err}");
    serde_json::from_str(&out).unwrap()
}

fn decodeClean(path: &Path, extra: &[&str]) {
    let p = path.to_string_lossy();
    let mut args: Vec<&str> = vec!["-hide_banner", "-v", "error"];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["-i", &p, "-map", "0", "-f", "null", "-"]);
    let (ok, _, err) = run("ffmpeg", &args);
    assert!(ok, "decode failed: {err}");
    assert!(err.trim().is_empty(), "decode errors {extra:?}: {err}");
}

fn num(v: &serde_json::Value) -> f64 {
    v.as_str().map(|s| s.parse().unwrap()).or(v.as_f64()).unwrap()
}

fn validate(path: &Path, e: &Expect) {
    let j = probe(path);
    let streams = j["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 1 + e.audio.len());
    let v = &streams[0];
    assert_eq!(v["codec_name"], e.videoCodec);
    assert_eq!(v["width"], 1280);
    assert_eq!(v["height"], 720);
    assert_eq!(v["r_frame_rate"], "60/1");
    assert_eq!(v["pix_fmt"], "yuv420p");
    assert_eq!(v["tags"]["title"], "Tela");
    assert_eq!(num(&v["nb_read_packets"]) as usize, e.videoFrames);
    let vd = parseTagDuration(v["tags"]["DURATION"].as_str().unwrap());
    assert!((vd - e.videoEnd as f64 / 1e7).abs() < 0.1, "video duration {vd}");
    let mut maxEnd = e.videoEnd;
    for (i, (codecName, name, end)) in e.audio.iter().enumerate() {
        let s = &streams[i + 1];
        assert_eq!(s["codec_name"], *codecName);
        assert_eq!(s["tags"]["title"], name.as_str());
        let d = parseTagDuration(s["tags"]["DURATION"].as_str().unwrap());
        assert!((d - *end as f64 / 1e7).abs() < 0.1, "audio {name} duration {d}");
        maxEnd = maxEnd.max(*end);
    }
    assert_eq!(streams[1]["disposition"]["default"], 1);
    assert_eq!(streams[2]["disposition"]["default"], 0);
    let fd = num(&j["format"]["duration"]);
    assert!((fd - maxEnd as f64 / 1e7).abs() < 0.1, "format duration {fd}");
    assert_eq!(j["format"]["format_name"], "matroska,webm");
    assert!(j["format"]["tags"]["title"].as_str().unwrap().starts_with("Lance test"));
    decodeClean(path, &[]);
    decodeClean(path, &["-ss", "2.5"]);
    let p = path.to_string_lossy();
    let (ok, out, err) = run("ffprobe", &["-v", "error", "-read_intervals", "2.5%+#1", "-select_streams", "v:0", "-show_entries", "packet=pts_time,flags", "-of", "csv=p=0", &p]);
    assert!(ok && err.trim().is_empty(), "seek probe failed: {err}");
    let first = out.lines().next().expect("no packet after seek");
    let mut cols = first.split(',');
    let t: f64 = cols.next().unwrap().parse().unwrap();
    assert!(cols.next().unwrap().starts_with('K'), "seek did not land on keyframe: {first}");
    assert!((1.99..=3.01).contains(&t), "seek landed at {t}");
    println!("{}: ok, format duration {fd:.3}s, seek landed at {t}s", path.display());
}

#[test]
fn hevcWithTwoAacTracks() {
    let (path, e) = muxCase("hevc_aac2", VideoCodecId::Hevc, false, None);
    verifyStructure(&path, 4);
    validate(&path, &e);
}

#[test]
fn h264WithTwoAacTracks() {
    let (path, e) = muxCase("h264_aac2", VideoCodecId::H264, false, None);
    verifyStructure(&path, 4);
    validate(&path, &e);
}

#[test]
fn av1WithAacAndOpus() {
    let (path, e) = muxCase("av1_aac2_opus", VideoCodecId::Av1, true, None);
    verifyStructure(&path, 4);
    validate(&path, &e);
}

#[test]
fn crashWithoutFinishStillDecodes() {
    let (path, _) = muxCase("hevc_crash", VideoCodecId::Hevc, false, Some(500));
    let p = path.to_string_lossy().into_owned();
    decodeClean(&path, &[]);
    let (ok, out, err) = run("ffprobe", &["-v", "error", "-select_streams", "v:0", "-count_packets", "-show_entries", "stream=nb_read_packets:format=duration", "-of", "json", &p]);
    assert!(ok && err.trim().is_empty(), "probe of crashed file: {err}");
    let j: serde_json::Value = serde_json::from_str(&out).unwrap();
    let packets = num(&j["streams"][0]["nb_read_packets"]) as usize;
    assert!(packets >= 60, "crashed file has only {packets} video packets");
    println!("crashed file: {packets} video packets decodable");
}

#[test]
fn truncatedMidClusterStillDecodes() {
    let (path, _) = muxCase("h264_for_truncate", VideoCodecId::H264, false, None);
    let data = std::fs::read(&path).unwrap();
    let cut = outDir().join("h264_truncated.mkv");
    std::fs::write(&cut, &data[..data.len() * 6 / 10]).unwrap();
    let p = cut.to_string_lossy().into_owned();
    let (ok, out, err) = run("ffprobe", &["-v", "error", "-select_streams", "v:0", "-count_packets", "-show_entries", "stream=nb_read_packets", "-of", "csv=p=0", &p]);
    assert!(ok, "probe of truncated file failed: {err}");
    let packets: usize = out.trim().trim_end_matches(',').parse().unwrap();
    assert!(packets >= 100, "truncated file has only {packets} video packets");
    let (ok, _, err) = run("ffmpeg", &["-hide_banner", "-v", "error", "-i", &p, "-map", "0", "-f", "null", "-"]);
    assert!(ok, "decode of truncated file failed: {err}");
    println!("truncated file: {packets} video packets, decoder messages: {:?}", err.trim());
}

#[test]
fn longGopEarlyAudioSplitsClusters() {
    let raw = sample("in_longgop.h264", &["-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30", "-t", "12", "-c:v", "h264_nvenc", "-bf", "0", "-g", "1000", "-f", "h264"]);
    let (seq, mut video) = splitAnnexB(VideoCodecId::H264, &raw, 30.0);
    assert_eq!(video.len(), 360);
    assert_eq!(video.iter().filter(|f| f.key).count(), 1);
    let src = "sine=frequency=440:sample_rate=48000";
    sample("in440_12s.aac", &["-f", "lavfi", "-i", src, "-t", "12.3", "-ac", "2", "-af", "volume=-30dB", "-c:a", "aac", "-b:a", "128k", "-f", "adts"]);
    let mut audio = adts("in440_12s.aac", 440, 48_000, "Jogo");
    audio.spec.isDefault = true;
    for f in &mut video {
        f.pts += 3_000_000;
    }
    let specs = vec![TrackSpec::Video(VideoTrackSpec { codec: VideoCodecId::H264, width: 640, height: 360, sequenceHeader: seq, name: "Tela".into(), fps: 30.0 }), TrackSpec::Audio(audio.spec.clone())];
    let path = outDir().join("h264_longgop.mkv");
    let mut w = MkvWriter::create(&path, specs, "Lance test long gop").unwrap();
    let lists: Vec<&[Frame]> = vec![&video, &audio.frames];
    for e in arrivalOrder(&lists) {
        w.writeFrame(e.track, e.pts, e.key, &lists[e.track][e.index].data).unwrap();
    }
    w.finish().unwrap();
    let d = std::fs::read(&path).unwrap();
    let mut p = 0;
    readId(&d, &mut p);
    let (s, _) = readVint(&d, &mut p);
    p += s as usize;
    readId(&d, &mut p);
    readVint(&d, &mut p);
    let top = children(&d, p, d.len());
    let clusterTimes: Vec<u64> = top.iter().filter(|t| t.0 == 0x1F43B675).map(|c| {
        let k = children(&d, c.2, c.3);
        readUintAt(&d[k[0].2..k[0].3])
    }).collect();
    assert_eq!(clusterTimes[..5], [0, 3_000, 33_000, 63_000, 93_000]);
    assert!(clusterTimes[5..].iter().all(|t| *t >= 123_000) && clusterTimes.len() <= 6, "clusters {clusterTimes:?}");
    decodeClean(&path, &[]);
    decodeClean(&path, &["-ss", "7"]);
    for ss in ["2.517", "5.017", "6.983"] {
        decodeClean(&path, &["-ss", ss]);
    }
    let j = probe(&path);
    let v = &j["streams"][0];
    assert!((num(&v["start_time"]) - 0.3).abs() < 0.002, "video start {}", v["start_time"]);
    assert_eq!(num(&v["nb_read_packets"]) as usize, 360);
    let fd = num(&j["format"]["duration"]);
    assert!((fd - (audio.endHns as f64 / 1e7).max(12.3)).abs() < 0.1, "format duration {fd}");
    println!("long gop: clusters at {clusterTimes:?} x 0.1 ms, duration {fd}");
}
