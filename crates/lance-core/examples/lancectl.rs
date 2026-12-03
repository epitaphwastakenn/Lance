use serde_json::{Value, json};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

fn pipeName() -> String {
    let name = std::env::var("LANCE_PIPE").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| lance_ipc::pipeName.to_string());
    if name.starts_with(r"\\.\pipe\") { name } else { format!(r"\\.\pipe\{name}") }
}

fn connect() -> File {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match OpenOptions::new().read(true).write(true).open(pipeName()) {
            Ok(f) => return f,
            Err(e) if Instant::now() < deadline => {
                let _ = e;
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                eprintln!("não conectou em {}: {e}", pipeName());
                std::process::exit(2);
            }
        }
    }
}

struct Client {
    writer: File,
    reader: BufReader<File>,
    next: u64,
}

impl Client {
    fn new() -> Self {
        let f = connect();
        let reader = BufReader::new(f.try_clone().expect("clone"));
        Self { writer: f, reader, next: 1 }
    }

    fn line(&mut self) -> Value {
        let mut s = String::new();
        if self.reader.read_line(&mut s).unwrap_or(0) == 0 {
            eprintln!("conexão fechada");
            std::process::exit(3);
        }
        serde_json::from_str(s.trim()).expect("json")
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let text = serde_json::to_string(&json!({ "id": id, "method": method, "params": params })).unwrap();
        self.writer.write_all(format!("{text}\n").as_bytes()).unwrap();
        loop {
            let v = self.line();
            if v.get("id").and_then(|i| i.as_u64()) == Some(id) && v.get("ok").is_some() {
                return v;
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        eprintln!("uso: lancectl call <método> [json] | wait-buffered <s> [timeout] | wait-state <estado> [timeout] | events <segundos> [json de subscribe]");
        std::process::exit(1);
    };
    let mut c = Client::new();
    match cmd.as_str() {
        "call" => {
            let method = args.get(1).expect("método");
            let params = args.get(2).map(|p| if p.starts_with('@') { std::fs::read_to_string(&p[1..]).expect("arquivo") } else { p.clone() }).map(|p| serde_json::from_str(&p).expect("json")).unwrap_or(Value::Null);
            let t = Instant::now();
            let r = c.call(method, params);
            eprintln!("{method}: {} ms", t.elapsed().as_millis());
            println!("{}", serde_json::to_string(&r).unwrap());
            if r["ok"] != true {
                std::process::exit(4);
            }
        }
        "wait-buffered" => {
            let want: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10.0);
            let timeout: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(want * 2.0 + 30.0);
            let deadline = Instant::now() + Duration::from_secs_f64(timeout);
            loop {
                let r = c.call("getStatus", Value::Null);
                let have = r["result"]["bufferedSeconds"].as_f64().unwrap_or(0.0);
                if have >= want {
                    println!("{}", serde_json::to_string(&r["result"]).unwrap());
                    break;
                }
                if Instant::now() > deadline {
                    eprintln!("tempo esgotado: buffer {have} s; {}", r["result"]);
                    std::process::exit(5);
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        }
        "wait-state" => {
            let want = args.get(1).cloned().unwrap_or_else(|| "running".into());
            let timeout: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30.0);
            let deadline = Instant::now() + Duration::from_secs_f64(timeout);
            loop {
                let r = c.call("getStatus", Value::Null);
                if r["result"]["state"] == want.as_str() {
                    println!("{}", serde_json::to_string(&r["result"]).unwrap());
                    break;
                }
                if Instant::now() > deadline {
                    eprintln!("tempo esgotado: {}", r["result"]);
                    std::process::exit(5);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        "events" => {
            let seconds: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(5.0);
            let sub = args.get(2).map(|p| serde_json::from_str(p).expect("json")).unwrap_or(json!({ "status": true, "levels": false, "voice": true }));
            c.call("subscribe", sub);
            let f = c.reader.get_ref().try_clone().unwrap();
            let lines = std::sync::mpsc::channel();
            let tx = lines.0;
            std::thread::spawn(move || {
                let mut r = BufReader::new(f);
                loop {
                    let mut s = String::new();
                    if r.read_line(&mut s).unwrap_or(0) == 0 {
                        break;
                    }
                    if tx.send(s).is_err() {
                        break;
                    }
                }
            });
            let deadline = Instant::now() + Duration::from_secs_f64(seconds);
            while let Ok(s) = lines.1.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                print!("{s}");
            }
        }
        other => {
            eprintln!("comando desconhecido: {other}");
            std::process::exit(1);
        }
    }
}
