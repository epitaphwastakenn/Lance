use std::path::PathBuf;

fn utf16z(text: &str) -> Vec<u8> {
    text.encode_utf16().chain(std::iter::once(0)).flat_map(|u| u.to_le_bytes()).collect()
}

fn pad(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

fn node(key: &str, valueLength: u16, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut buf = vec![0, 0];
    buf.extend_from_slice(&valueLength.to_le_bytes());
    buf.extend_from_slice(&kind.to_le_bytes());
    buf.extend(utf16z(key));
    pad(&mut buf);
    buf.extend_from_slice(value);
    for c in children {
        pad(&mut buf);
        buf.extend_from_slice(c);
    }
    let len = buf.len() as u16;
    buf[..2].copy_from_slice(&len.to_le_bytes());
    buf
}

fn text(key: &str, value: &str) -> Vec<u8> {
    let v = utf16z(value);
    node(key, (v.len() / 2) as u16, 1, &v, &[])
}

fn fixedInfo(major: u32, minor: u32, patch: u32) -> Vec<u8> {
    let ms = (major << 16) | minor;
    let ls = patch << 16;
    [0xFEEF_04BDu32, 0x0001_0000, ms, ls, ms, ls, 0x3F, 0, 0x0004_0004, 1, 0, 0, 0].iter().flat_map(|d| d.to_le_bytes()).collect()
}

fn resource(kind: u16, name: u16, data: &[u8]) -> Vec<u8> {
    let real = kind != 0;
    let mut buf = Vec::new();
    buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
    buf.extend_from_slice(&32u32.to_le_bytes());
    for w in [0xFFFFu16, kind, 0xFFFF, name] {
        buf.extend_from_slice(&w.to_le_bytes());
    }
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&(if real { 0x0030u16 } else { 0 }).to_le_bytes());
    buf.extend_from_slice(&(if real { 0x0409u16 } else { 0 }).to_le_bytes());
    buf.extend_from_slice(&[0; 8]);
    buf.extend_from_slice(data);
    pad(&mut buf);
    buf
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let part = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let (major, minor, patch) = (part("CARGO_PKG_VERSION_MAJOR"), part("CARGO_PKG_VERSION_MINOR"), part("CARGO_PKG_VERSION_PATCH"));
    let productVersion = format!("{major}.{minor}.{patch}");
    let fileVersion = format!("{productVersion}.0");
    let strings = [
        ("CompanyName", "Lance"),
        ("FileDescription", "Lance Core"),
        ("FileVersion", fileVersion.as_str()),
        ("InternalName", "lance-core"),
        ("LegalCopyright", "Lance"),
        ("OriginalFilename", "lance-core.exe"),
        ("ProductName", "Lance"),
        ("ProductVersion", productVersion.as_str()),
    ];
    let table = node("040904b0", 0, 1, &[], &strings.iter().map(|(k, v)| text(k, v)).collect::<Vec<_>>());
    let stringInfo = node("StringFileInfo", 0, 1, &[], &[table]);
    let translation = node("Translation", 4, 0, &[0x09, 0x04, 0xB0, 0x04], &[]);
    let varInfo = node("VarFileInfo", 0, 1, &[], &[translation]);
    let info = node("VS_VERSION_INFO", 52, 0, &fixedInfo(major, minor, patch), &[stringInfo, varInfo]);
    let mut res = resource(0, 0, &[]);
    res.extend(resource(16, 1, &info));
    let Some(outDir) = std::env::var_os("OUT_DIR") else { return };
    let out = PathBuf::from(outDir).join("lance-core-version.res");
    if std::fs::write(&out, res).is_ok() && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins={}", out.display());
    }
}
