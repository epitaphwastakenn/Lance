#[path = "../tests/common/fakerelease.rs"]
mod fakerelease;

use fakerelease::{Fail, FakeRelease, Release};
use std::path::PathBuf;
use std::sync::Arc;

fn usage() -> ! {
    eprintln!("usage: fakerelease --dir <dir with Lance-Setup.exe> --tag v<x.y.z> [--port <n>] [--portfile <file>] [--fail hash|truncate|ratelimit|redirect-evil|missing-sums]");
    std::process::exit(2)
}

fn main() {
    let mut dir: Option<PathBuf> = None;
    let mut tag: Option<String> = None;
    let mut port = 0u16;
    let mut portfile: Option<PathBuf> = None;
    let mut fail = Fail::None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| usage());
        match a.as_str() {
            "--dir" => dir = Some(PathBuf::from(value())),
            "--tag" => tag = Some(value()),
            "--port" => port = value().parse().unwrap_or_else(|_| usage()),
            "--portfile" => portfile = Some(PathBuf::from(value())),
            "--fail" => fail = Fail::parse(&value()).unwrap_or_else(|| usage()),
            _ => usage(),
        }
    }
    let (Some(dir), Some(tag)) = (dir, tag) else { usage() };
    if !tag.starts_with('v') {
        eprintln!("fakerelease: the tag must look like v1.2.3");
        std::process::exit(2);
    }
    let setupPath = dir.join(fakerelease::setupName);
    let setup = std::fs::read(&setupPath).unwrap_or_else(|e| {
        eprintln!("fakerelease: reading {}: {e}", setupPath.display());
        std::process::exit(1)
    });
    let server = FakeRelease::start(port, Release { tag: tag.clone(), setup: Arc::new(setup), fail }, true).unwrap_or_else(|e| {
        eprintln!("fakerelease: {e}");
        std::process::exit(1)
    });
    println!("fakerelease: {} on 127.0.0.1:{} (fail {fail:?}), sha256 {}", tag, server.port, server.sha());
    println!("fakerelease: api http://127.0.0.1:{}/repos/<owner>/<repo> (any owner and repo)", server.port);
    if let Some(p) = portfile {
        let tmp = p.with_extension("tmp");
        if let Err(e) = std::fs::write(&tmp, server.port.to_string()).and_then(|_| std::fs::rename(&tmp, &p)) {
            eprintln!("fakerelease: writing {}: {e}", p.display());
            std::process::exit(1);
        }
    }
    loop {
        std::thread::park();
    }
}
