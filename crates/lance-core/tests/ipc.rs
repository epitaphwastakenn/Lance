use crossbeam_channel::{Receiver, unbounded};
use lance_core::config::{ConfigStore, DefaultDirs};
use lance_core::engine::Engine;
use lance_core::ipcserver::{EventBus, IpcServer};
use lance_core::sounds::Sounds;
use lance_ipc::{Config, events};
use serde_json::{Value, json};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Pipes::PeekNamedPipe;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

struct TestClient {
    writer: File,
    lines: Receiver<Value>,
    closed: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
}

impl Drop for TestClient {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_secs(2);
        while !self.closed.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn connect(name: &str) -> std::io::Result<TestClient> {
    let file = OpenOptions::new().read(true).write(true).open(name)?;
    let reader = file.try_clone()?;
    let (tx, lines) = unbounded();
    let closed = Arc::new(AtomicBool::new(false));
    let c = closed.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let paused = Arc::new(AtomicBool::new(false));
    let (st, pa) = (stop.clone(), paused.clone());
    std::thread::spawn(move || {
        let handle = HANDLE(reader.as_raw_handle());
        let mut pending: Vec<u8> = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if st.load(Ordering::SeqCst) {
                break;
            }
            if pa.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            let mut available = 0u32;
            if unsafe { PeekNamedPipe(handle, None, 0, None, Some(&mut available), None) }.is_err() {
                break;
            }
            if available == 0 {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            let want = (available as usize).min(buf.len());
            let n = match (&reader).read(&mut buf[..want]) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            pending.extend_from_slice(&buf[..n]);
            while let Some(pos) = pending.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = pending.drain(..=pos).collect();
                let v: Value = serde_json::from_slice(&line[..line.len() - 1]).expect("linha JSON");
                if tx.send(v).is_err() {
                    break;
                }
            }
        }
        c.store(true, Ordering::SeqCst);
    });
    Ok(TestClient { writer: file, lines, closed, stop, paused })
}

impl TestClient {
    fn send(&mut self, text: &str) {
        self.writer.write_all(text.as_bytes()).unwrap();
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        let line = serde_json::to_string(&json!({ "id": id, "method": method, "params": params })).unwrap();
        self.send(&format!("{line}\n"));
        self.response(id)
    }

    fn response(&self, id: u64) -> Value {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let v = self.lines.recv_timeout(left).unwrap_or_else(|_| panic!("sem resposta para {id}"));
            if v.get("id").and_then(|i| i.as_u64()) == Some(id) && v.get("ok").is_some() {
                return v;
            }
        }
    }

    fn event(&self, name: &str) -> Value {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let v = self.lines.recv_timeout(left).unwrap_or_else(|_| panic!("sem evento {name}"));
            if v.get("event").and_then(|e| e.as_str()) == Some(name) {
                return v["data"].clone();
            }
        }
    }
}

fn connectRetry(name: &str) -> TestClient {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match connect(name) {
            Ok(c) => return c,
            Err(e) if Instant::now() < deadline => {
                let _ = e;
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => panic!("não conectou: {e}"),
        }
    }
}

#[test]
fn ipcEndToEnd() {
    let dir = lance_core::util::testDir("ipc-it");
    lance_core::logging::init(&dir.join("core.log"));
    let store = ConfigStore { path: dir.join("config.json"), dirs: DefaultDirs { clips: dir.join("clips"), recordings: dir.join("rec"), buffer: dir.join("buffer") } };
    let config = store.loadOrDefault();
    let bus = EventBus::new();
    let engine = Engine::new(store, config.clone(), bus.clone(), Arc::new(Sounds::new(0.0, false)));
    let quit = Arc::new(AtomicBool::new(false));
    let q = quit.clone();
    engine.setQuitListener(Box::new(move || q.store(true, Ordering::SeqCst)));
    let pipe = format!(r"\\.\pipe\lance-core-test-{}", std::process::id());
    let server = IpcServer::start(&pipe, engine.clone(), bus.clone()).unwrap();
    assert!(IpcServer::start(&pipe, engine.clone(), bus.clone()).is_err(), "segundo servidor no mesmo nome deve falhar");

    let mut a = connectRetry(&pipe);
    let mut b = connectRetry(&pipe);

    let r = a.request(1, "getConfig", Value::Null);
    assert_eq!(r["ok"], true);
    let got: Config = serde_json::from_value(r["result"].clone()).unwrap();
    assert_eq!(got, config);

    let r = b.request(2, "subscribe", json!({ "status": true, "levels": false, "voice": false }));
    assert_eq!(r["ok"], true);
    assert!(r["result"].is_null());
    let status = b.event(events::status);
    assert_eq!(status["bufferTargetSeconds"], config.buffer.seconds);

    let mut changed = got.clone();
    changed.video.fps = 144;
    changed.buffer.seconds = 5;
    let r = a.request(3, "setConfig", serde_json::to_value(&changed).unwrap());
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["result"]["video"]["fps"], 144);
    assert_eq!(r["result"]["buffer"]["seconds"], 10);
    let ev = b.event(events::configChanged);
    assert_eq!(ev["video"]["fps"], 144);
    let onDisk: Config = serde_json::from_str(&std::fs::read_to_string(dir.join("config.json")).unwrap()).unwrap();
    assert_eq!(onDisk.video.fps, 144);

    let mut bad = changed.clone();
    bad.hotkeys[0].keys = "Alt+Xyz".into();
    let r = a.request(4, "setConfig", serde_json::to_value(&bad).unwrap());
    assert_eq!(r["ok"], false);
    assert_eq!(r["errorCode"], "config.hotkeyInvalid", "{r}");
    assert_eq!(r["error"], "Invalid shortcut: Unknown key \"Xyz\" in \"Alt+Xyz\"", "{r}");
    assert_eq!(r["errorArgs"], json!(["Unknown key \"Xyz\" in \"Alt+Xyz\""]), "{r}");
    let r = a.request(41, "clip", json!({ "seconds": 30 }));
    assert_eq!(r["errorCode"], "buffer.starting", "{r}");
    assert_eq!(r["error"], "The replay buffer is still starting", "{r}");

    let mut pt = changed.clone();
    pt.general.language = "pt-br".into();
    let r = a.request(42, "setConfig", serde_json::to_value(&pt).unwrap());
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["result"]["general"]["language"], "pt-BR");
    assert_eq!(b.event(events::configChanged)["general"]["language"], "pt-BR");
    let r = a.request(43, "setConfig", serde_json::to_value(&bad).unwrap());
    assert_eq!(r["errorCode"], "config.hotkeyInvalid", "{r}");
    assert_eq!(r["error"], "Atalho inválido: Tecla desconhecida \"Xyz\" em \"Alt+Xyz\"", "{r}");

    let missingId = r"\\.\DISPLAY97";
    let mut missing = pt.clone();
    missing.video.monitorId = missingId.into();
    let r = a.request(44, "setConfig", serde_json::to_value(&missing).unwrap());
    assert_eq!(r["ok"], true, "{r}");
    let ev = b.event(events::error);
    assert_eq!(ev["code"], "monitor.notConnected", "{ev}");
    assert_eq!(ev["args"], json!([missingId]), "{ev}");
    assert_eq!(ev["message"], format!("O monitor {missingId} não está conectado; a captura fica parada até ele voltar"), "{ev}");
    assert_eq!(b.event(events::configChanged)["video"]["monitorId"], missingId);
    let r = a.request(45, "setConfig", serde_json::to_value(&pt).unwrap());
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(b.event(events::configChanged)["video"]["monitorId"], "");

    a.send("isto não é json\n");
    let r = a.response(0);
    assert_eq!(r["ok"], false);
    assert_eq!(r["errorCode"], "ipc.badRequest", "{r}");
    assert!(r["error"].as_str().unwrap().starts_with("Requisição inválida"), "{r}");
    let r = a.request(5, "naoExiste", Value::Null);
    assert!(r["error"].as_str().unwrap().contains("Método desconhecido"));
    assert_eq!(r["errorCode"], "ipc.unknownMethod");
    assert_eq!(r["errorArgs"], json!(["naoExiste"]));
    let r = a.request(6, "clip", json!({ "seconds": 30 }));
    assert_eq!(r["errorCode"], "buffer.starting", "{r}");
    assert_eq!(r["error"], "O buffer de replay ainda está iniciando", "{r}");
    let r = a.request(7, "listMonitors", Value::Null);
    let monitors = r["result"].as_array().unwrap();
    assert!(!monitors.is_empty() && monitors[0]["primary"] == true, "{r}");

    a.send("{\"id\":8,\"method\":\"getStatus\"}\r\n{\"id\":9,\"method\":\"getConfig\"}\n\n{\"id\":10,");
    std::thread::sleep(Duration::from_millis(50));
    a.send("\"method\":\"getStatus\",\"params\":null}\n");
    assert_eq!(a.response(8)["ok"], true);
    assert_eq!(a.response(9)["result"]["video"]["fps"], 144);
    assert_eq!(a.response(10)["ok"], true);

    let r = a.request(11, "setVoiceEnabled", json!({ "enabled": false }));
    assert_eq!(r["result"]["voice"], "off");
    assert_eq!(b.event(events::configChanged)["voice"]["enabled"], false);

    let mut tester = connectRetry(&pipe);
    assert_eq!(tester.request(12, "voiceTest", json!({ "enabled": true }))["ok"], true);
    assert_eq!(a.request(13, "getStatus", Value::Null)["result"]["voiceTestMode"], true);
    assert_eq!(a.request(14, "voiceTest", json!({ "enabled": true }))["ok"], true);
    drop(tester);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(a.request(15, "getStatus", Value::Null)["result"]["voiceTestMode"], true, "o teste pertence ao cliente a agora");
    let mut tester = connectRetry(&pipe);
    assert_eq!(tester.request(16, "voiceTest", json!({ "enabled": true }))["ok"], true);
    drop(tester);
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut next = 100;
    loop {
        let r = a.request(next, "getStatus", Value::Null);
        next += 1;
        if r["result"]["voiceTestMode"] == false {
            assert_eq!(r["result"]["voice"], "off");
            break;
        }
        assert!(Instant::now() < deadline, "modo de teste continuou ligado depois que o cliente saiu");
        std::thread::sleep(Duration::from_millis(20));
    }
    let r = a.request(17, "clip", json!({ "seconds": 0 }));
    assert_eq!(r["errorCode"], "buffer.starting", "{r}");

    let mut slow = connectRetry(&pipe);
    let r = slow.request(20, "subscribe", json!({ "status": false, "levels": true, "voice": false }));
    assert_eq!(r["ok"], true);
    slow.paused.store(true, Ordering::SeqCst);
    let big = json!({ "tracks": [{ "trackId": "x".repeat(20_000), "peakDb": -10.0, "rmsDb": -20.0 }] });
    let t = Instant::now();
    for _ in 0..2000 {
        bus.emit(events::levels, &big);
    }
    assert!(t.elapsed() < Duration::from_secs(2), "emissão bloqueou: {:?}", t.elapsed());
    let r = a.request(21, "getStatus", Value::Null);
    assert_eq!(r["ok"], true);
    let queued = lance_core::ipcserver::queuedFor(&bus);
    assert!(queued.iter().all(|&q| q <= lance_core::ipcserver::levelsQueueLimit), "{queued:?}");
    slow.paused.store(false, Ordering::SeqCst);
    let mut received = 0;
    while slow.lines.recv_timeout(Duration::from_millis(300)).is_ok() {
        received += 1;
    }
    assert!(received >= 1 && received < 20, "lento recebeu {received}");
    eprintln!("cliente lento: 2000 eventos levels emitidos, {received} entregues");

    let mut extra = Vec::new();
    for _ in 0..5 {
        extra.push(connectRetry(&pipe));
    }
    std::thread::sleep(Duration::from_millis(100));
    let ninth = connect(&pipe);
    assert!(ninth.is_err(), "nono cliente deveria ser recusado");
    drop(extra.pop());
    let mut again = connectRetry(&pipe);
    assert_eq!(again.request(30, "getStatus", Value::Null)["ok"], true);

    let r = a.request(40, "shutdown", Value::Null);
    assert_eq!(r["ok"], true);
    assert!(quit.load(Ordering::SeqCst));
    assert!(b.event(events::shuttingDown).is_null());

    let t = Instant::now();
    server.stop();
    assert!(t.elapsed() < Duration::from_secs(3), "stop demorou {:?}", t.elapsed());
    let deadline = Instant::now() + Duration::from_secs(3);
    while !(a.closed.load(Ordering::SeqCst) && b.closed.load(Ordering::SeqCst)) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(a.closed.load(Ordering::SeqCst) && b.closed.load(Ordering::SeqCst));
    assert!(connect(&pipe).is_err());
    drop(slow);
}
