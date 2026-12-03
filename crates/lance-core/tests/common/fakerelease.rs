#![allow(dead_code)]

use lance_core::updater::hash::sha256Hex;
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const setupName: &str = "Lance-Setup.exe";
pub const sumsName: &str = "SHA256SUMS.txt";
pub const etag: &str = "\"1\"";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    None,
    Hash,
    Truncate,
    RateLimit,
    RedirectEvil,
    MissingSums,
}

impl Fail {
    pub fn parse(text: &str) -> Option<Fail> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "none" => Some(Fail::None),
            "hash" => Some(Fail::Hash),
            "truncate" => Some(Fail::Truncate),
            "ratelimit" => Some(Fail::RateLimit),
            "redirect-evil" => Some(Fail::RedirectEvil),
            "missing-sums" => Some(Fail::MissingSums),
            _ => None,
        }
    }
}

pub struct Release {
    pub tag: String,
    pub setup: Arc<Vec<u8>>,
    pub fail: Fail,
}

struct Shared {
    release: Release,
    sha: String,
    sums: String,
    port: u16,
    log: Mutex<Vec<String>>,
    setupTransfers: AtomicUsize,
    sig: AtomicUsize,
    stop: AtomicBool,
    echo: bool,
    rateReset: u64,
}

pub struct FakeRelease {
    pub port: u16,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

fn nowUnix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl FakeRelease {
    pub fn start(port: u16, release: Release, echo: bool) -> std::io::Result<FakeRelease> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        let port = listener.local_addr()?.port();
        let sha = sha256Hex(&release.setup).map_err(|e| std::io::Error::other(format!("{e:#}")))?;
        let sums = format!("{}  {}-portable.zip\n{sha}  {setupName}\n", "0".repeat(64), release.tag.trim_start_matches('v'));
        let shared = Arc::new(Shared { release, sha, sums, port, log: Mutex::new(Vec::new()), setupTransfers: AtomicUsize::new(0), sig: AtomicUsize::new(0), stop: AtomicBool::new(false), echo, rateReset: nowUnix() + 3600 });
        let s = shared.clone();
        let thread = std::thread::Builder::new().name("fakerelease".into()).spawn(move || {
            for conn in listener.incoming() {
                if s.stop.load(Ordering::Acquire) {
                    break;
                }
                let Ok(stream) = conn else { continue };
                let s2 = s.clone();
                let _ = std::thread::Builder::new().name("fakerelease-conn".into()).spawn(move || serve(&s2, stream));
            }
        })?;
        Ok(FakeRelease { port, shared, thread: Some(thread) })
    }

    pub fn base(&self) -> String {
        format!("http://127.0.0.1:{}/repos/o/r", self.port)
    }

    pub fn sha(&self) -> String {
        self.shared.sha.clone()
    }

    pub fn rateReset(&self) -> u64 {
        self.shared.rateReset
    }

    pub fn log(&self) -> Vec<String> {
        self.shared.log.lock().unwrap().clone()
    }

    pub fn count(&self, needle: &str) -> usize {
        self.log().iter().filter(|l| l.contains(needle)).count()
    }

    pub fn setupTransfers(&self) -> usize {
        self.shared.setupTransfers.load(Ordering::Acquire)
    }
}

impl Drop for FakeRelease {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect_timeout(&([127, 0, 0, 1], self.port).into(), Duration::from_secs(1));
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Request {
    path: String,
    headers: Vec<(String, String)>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

fn readRequest(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let _method = parts.next()?;
    let path = parts.next()?.to_string();
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).ok()? == 0 {
            break;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((n, v)) = h.split_once(':') {
            headers.push((n.trim().to_string(), v.trim().to_string()));
        }
    }
    Some(Request { path, headers })
}

fn record(s: &Shared, text: String) {
    if s.echo {
        println!("{text}");
        let _ = std::io::stdout().flush();
    }
    s.log.lock().unwrap().push(text);
}

fn head(stream: &mut TcpStream, status: &str, headers: &[(&str, String)], length: usize) -> std::io::Result<()> {
    let mut text = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {length}\r\n");
    for (n, v) in headers {
        text.push_str(&format!("{n}: {v}\r\n"));
    }
    text.push_str("\r\n");
    stream.write_all(text.as_bytes())
}

fn send(stream: &mut TcpStream, status: &str, headers: &[(&str, String)], body: &[u8]) -> std::io::Result<()> {
    head(stream, status, headers, body.len())?;
    stream.write_all(body)
}

fn releaseJson(s: &Shared) -> Vec<u8> {
    let r = &s.release;
    let dl = |name: &str| format!("http://127.0.0.1:{}/dl/{}/{name}", s.port, r.tag);
    let mut assets = vec![json!({ "name": setupName, "size": r.setup.len(), "state": "uploaded", "browser_download_url": dl(setupName), "digest": format!("sha256:{}", s.sha), "content_type": "application/x-msdownload" })];
    if s.release.fail != Fail::MissingSums {
        assets.push(json!({ "name": sumsName, "size": s.sums.len(), "state": "uploaded", "browser_download_url": dl(sumsName), "digest": null, "content_type": "text/plain" }));
    }
    let v = json!({
        "tag_name": r.tag,
        "name": format!("Lance {}", r.tag.trim_start_matches('v')),
        "draft": false,
        "prerelease": false,
        "body": "### Added\n- Test release from fakerelease.",
        "html_url": format!("https://github.com/epitaphwastakenn/Lance/releases/tag/{}", r.tag),
        "published_at": "2026-12-10T12:00:00Z",
        "assets": assets
    });
    serde_json::to_vec_pretty(&v).unwrap_or_default()
}

fn serve(s: &Shared, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let Some(req) = readRequest(&stream) else { return };
    let path = req.path.clone();
    let route = path.split('?').next().unwrap_or("").to_string();
    let result = if route.starts_with("/repos/") && route.ends_with("/releases/latest") {
        let inm = req.header("If-None-Match").unwrap_or("").to_string();
        if s.release.fail == Fail::RateLimit {
            record(s, format!("GET {path} -> 403"));
            send(&mut stream, "403 Forbidden", &[("x-ratelimit-remaining", "0".into()), ("x-ratelimit-reset", s.rateReset.to_string()), ("Content-Type", "application/json".into())], br#"{"message":"API rate limit exceeded"}"#)
        } else if inm == etag {
            record(s, format!("GET {path} if-none-match={inm} -> 304"));
            head(&mut stream, "304 Not Modified", &[("ETag", etag.into())], 0)
        } else {
            record(s, format!("GET {path} -> 200"));
            send(&mut stream, "200 OK", &[("ETag", etag.into()), ("Content-Type", "application/json".into())], &releaseJson(s))
        }
    } else if let Some(rest) = route.strip_prefix("/dl/") {
        let name = rest.rsplit('/').next().unwrap_or("").to_string();
        if s.release.fail == Fail::RedirectEvil && name == setupName {
            record(s, format!("GET {path} -> 302 http://example.invalid/x"));
            send(&mut stream, "302 Found", &[("Location", "http://example.invalid/x".into())], b"")
        } else {
            let n = s.sig.fetch_add(1, Ordering::AcqRel) + 1;
            let to = format!("/cdn/{name}?sig={n}");
            record(s, format!("GET {path} -> 302 {to}"));
            send(&mut stream, "302 Found", &[("Location", to)], b"")
        }
    } else if let Some(name) = route.strip_prefix("/cdn/") {
        serveAsset(s, &mut stream, &req, name)
    } else {
        record(s, format!("GET {path} -> 404"));
        send(&mut stream, "404 Not Found", &[], b"not found")
    };
    let _ = result;
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Both);
}

fn serveAsset(s: &Shared, stream: &mut TcpStream, req: &Request, name: &str) -> std::io::Result<()> {
    let path = &req.path;
    let range = req.header("Range").map(|r| r.to_string());
    let note = range.as_ref().map(|r| format!(" Range: {r}")).unwrap_or_default();
    if name == sumsName {
        record(s, format!("GET {path}{note} -> 200"));
        return send(stream, "200 OK", &[("Content-Type", "text/plain".into())], s.sums.as_bytes());
    }
    if name != setupName {
        record(s, format!("GET {path}{note} -> 404"));
        return send(stream, "404 Not Found", &[], b"not found");
    }
    let data: Vec<u8> = if s.release.fail == Fail::Hash { s.release.setup.iter().map(|b| !b).collect() } else { s.release.setup.to_vec() };
    let total = data.len();
    let start = match range.as_deref().and_then(|r| r.trim().strip_prefix("bytes=")).and_then(|r| r.strip_suffix('-')).and_then(|n| n.parse::<usize>().ok()) {
        Some(n) if n >= total => {
            record(s, format!("GET {path}{note} -> 416"));
            return send(stream, "416 Range Not Satisfiable", &[("Content-Range", format!("bytes */{total}"))], b"");
        }
        Some(n) => Some(n),
        None => None,
    };
    let transfer = s.setupTransfers.fetch_add(1, Ordering::AcqRel);
    let (status, from) = match start {
        Some(n) => ("206 Partial Content", n),
        None => ("200 OK", 0),
    };
    let body = &data[from..];
    let mut headers = vec![("Content-Type", "application/octet-stream".to_string()), ("Accept-Ranges", "bytes".to_string())];
    if start.is_some() {
        headers.push(("Content-Range", format!("bytes {from}-{}/{total}", total - 1)));
    }
    let cut = (s.release.fail == Fail::Truncate && transfer == 0).then(|| total * 2 / 5);
    record(s, format!("GET {path}{note} -> {}{}", &status[..3], if cut.is_some() { " (truncated)" } else { "" }));
    head(stream, status, &headers, body.len())?;
    let limit = cut.unwrap_or(body.len()).min(body.len());
    for chunk in body[..limit].chunks(64 * 1024) {
        stream.write_all(chunk)?;
    }
    Ok(())
}
