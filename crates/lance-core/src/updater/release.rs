use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

pub const setupAsset: &str = "Lance-Setup.exe";
pub const sumsAsset: &str = "SHA256SUMS.txt";
pub const maxNotesBytes: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Ver {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Ver {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Ver {
        Ver { major, minor, patch }
    }
}

impl FromStr for Ver {
    type Err = String;

    fn from_str(text: &str) -> Result<Ver, String> {
        let t = text.trim();
        let t = t.strip_prefix('v').unwrap_or(t);
        let parts: Vec<&str> = t.split('.').collect();
        if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || p.len() > 9 || !p.bytes().all(|b| b.is_ascii_digit())) {
            return Err(format!("not a version: {text:?}"));
        }
        let n = |i: usize| parts[i].parse::<u32>().map_err(|_| format!("not a version: {text:?}"));
        Ok(Ver { major: n(0)?, minor: n(1)?, patch: n(2)? })
    }
}

impl fmt::Display for Ver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl Serialize for Ver {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Ver {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Ver, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

pub fn parseTag(tag: &str) -> Option<Ver> {
    let rest = tag.strip_prefix('v')?;
    if rest.starts_with('v') {
        return None;
    }
    rest.parse().ok()
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GhAsset {
    pub name: String,
    pub size: u64,
    pub state: String,
    pub browser_download_url: String,
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GhRelease {
    pub tag_name: String,
    pub name: Option<String>,
    pub draft: bool,
    pub prerelease: bool,
    pub body: Option<String>,
    pub html_url: String,
    pub published_at: Option<String>,
    pub assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ignored {
    Draft,
    Prerelease,
    BadTag,
    NotNewer,
    Skipped,
    NoSetup,
    NoSums,
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub version: Ver,
    pub tag: String,
    pub setup: GhAsset,
    pub sums: GhAsset,
    pub notes: String,
    pub pageUrl: String,
    pub publishedAt: String,
}

fn uploaded(a: &GhAsset) -> bool {
    a.state == "uploaded"
}

pub fn select(r: &GhRelease, current: Ver, skip: Option<Ver>) -> Result<Candidate, Ignored> {
    if r.draft {
        return Err(Ignored::Draft);
    }
    if r.prerelease {
        return Err(Ignored::Prerelease);
    }
    let version = parseTag(&r.tag_name).ok_or(Ignored::BadTag)?;
    if version <= current {
        return Err(Ignored::NotNewer);
    }
    if skip == Some(version) {
        return Err(Ignored::Skipped);
    }
    let setup = r.assets.iter().find(|a| a.name == setupAsset && uploaded(a) && a.size > 0 && !a.browser_download_url.is_empty()).ok_or(Ignored::NoSetup)?;
    let sums = r.assets.iter().find(|a| a.name == sumsAsset && uploaded(a) && !a.browser_download_url.is_empty()).ok_or(Ignored::NoSums)?;
    Ok(Candidate {
        version,
        tag: r.tag_name.clone(),
        setup: setup.clone(),
        sums: sums.clone(),
        notes: truncateNotes(r.body.as_deref().unwrap_or(""), maxNotesBytes),
        pageUrl: r.html_url.clone(),
        publishedAt: r.published_at.clone().unwrap_or_default(),
    })
}

pub fn truncateNotes(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_string();
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

pub fn parseSums(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.len() < 66 || !line.is_char_boundary(64) || !line.is_char_boundary(65) {
            continue;
        }
        let (hash, rest) = line.split_at(64);
        if !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let Some(name) = rest.strip_prefix(' ').and_then(|r| r.strip_prefix([' ', '*'])) else { continue };
        if name.is_empty() {
            continue;
        }
        out.push((hash.to_ascii_lowercase(), name.to_string()));
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShaError {
    Missing,
    DigestMismatch,
}

pub fn setupSha(sums: &[(String, String)], digest: Option<&str>) -> Result<String, ShaError> {
    let listed = sums.iter().find(|(_, n)| n == setupAsset).map(|(h, _)| h.clone()).ok_or(ShaError::Missing)?;
    if let Some(d) = digest.map(str::trim).filter(|d| !d.is_empty()) {
        let hex = d.strip_prefix("sha256:").unwrap_or(d);
        if !hex.eq_ignore_ascii_case(&listed) {
            return Err(ShaError::DigestMismatch);
        }
    }
    Ok(listed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(t: &str) -> Ver {
        t.parse().unwrap()
    }

    #[test]
    fn versionsParseAndOrder() {
        assert_eq!(v("1.2.3"), Ver::new(1, 2, 3));
        assert_eq!(v("v1.2.3"), Ver::new(1, 2, 3));
        assert_eq!(v("v10.0.0"), Ver::new(10, 0, 0));
        for bad in ["1.2", "v1.2.3-rc1", "1.2.3.4", "x1.2.3", "", "1..3", "1.2.3+b", " v", "vv1.2.3", "-1.2.3"] {
            assert!(bad.parse::<Ver>().is_err(), "{bad}");
        }
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert!(v("1.0.1") > v("1.0.0"));
        assert_eq!(v("v2.0.1").to_string(), "2.0.1");
        assert_eq!(parseTag("v1.2.3"), Some(Ver::new(1, 2, 3)));
        assert_eq!(parseTag("1.2.3"), None);
        assert_eq!(parseTag("v1.2.3-beta"), None);
        assert_eq!(serde_json::to_string(&v("1.2.3")).unwrap(), "\"1.2.3\"");
        assert_eq!(serde_json::from_str::<Ver>("\"v4.5.6\"").unwrap(), Ver::new(4, 5, 6));
    }

    fn fixture(name: &str) -> GhRelease {
        let text = match name {
            "newer" => include_str!("../../tests/data/release-newer.json"),
            "draft" => include_str!("../../tests/data/release-draft.json"),
            "prerelease" => include_str!("../../tests/data/release-prerelease.json"),
            "nosums" => include_str!("../../tests/data/release-nosums.json"),
            "uploading" => include_str!("../../tests/data/release-uploading.json"),
            "badtag" => include_str!("../../tests/data/release-badtag.json"),
            _ => panic!("{name}"),
        };
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn releaseSelection() {
        let cur = v("1.0.0");
        let c = select(&fixture("newer"), cur, None).unwrap();
        assert_eq!(c.version, v("1.1.0"));
        assert_eq!(c.tag, "v1.1.0");
        assert_eq!(c.setup.size, 1234);
        assert!(c.setup.browser_download_url.ends_with("/Lance-Setup.exe"));
        assert!(c.sums.browser_download_url.ends_with("/SHA256SUMS.txt"));
        assert_eq!(c.pageUrl, "https://github.com/epitaphwastakenn/Lance/releases/tag/v1.1.0");
        assert_eq!(c.publishedAt, "2026-12-10T12:00:00Z");
        assert!(c.notes.contains("Automatic updates"));
        assert_eq!(select(&fixture("newer"), v("1.1.0"), None).unwrap_err(), Ignored::NotNewer);
        assert_eq!(select(&fixture("newer"), v("1.2.0"), None).unwrap_err(), Ignored::NotNewer);
        assert_eq!(select(&fixture("newer"), cur, Some(v("1.1.0"))).unwrap_err(), Ignored::Skipped);
        assert!(select(&fixture("newer"), cur, Some(v("1.0.5"))).is_ok());
        assert_eq!(select(&fixture("draft"), cur, None).unwrap_err(), Ignored::Draft);
        assert_eq!(select(&fixture("prerelease"), cur, None).unwrap_err(), Ignored::Prerelease);
        assert_eq!(select(&fixture("nosums"), cur, None).unwrap_err(), Ignored::NoSums);
        assert_eq!(select(&fixture("uploading"), cur, None).unwrap_err(), Ignored::NoSetup);
        assert_eq!(select(&fixture("badtag"), cur, None).unwrap_err(), Ignored::BadTag);
        let unknown: GhRelease = serde_json::from_str(r#"{ "tag_name": "v9.0.0", "assets": [], "extra": { "x": 1 }, "body": null, "name": null }"#).unwrap();
        assert_eq!(select(&unknown, cur, None).unwrap_err(), Ignored::NoSetup);
    }

    #[test]
    fn notesAreTruncatedOnACharBoundary() {
        let text = "é".repeat(10);
        assert_eq!(truncateNotes(&text, 5), "éé");
        assert_eq!(truncateNotes("abc", 16), "abc");
        let big = "x".repeat(maxNotesBytes + 10);
        assert_eq!(truncateNotes(&big, maxNotesBytes).len(), maxNotesBytes);
    }

    #[test]
    fn sumsParsing() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let text = format!("{a}  Lance-1.1.0-portable.zip\r\n{b} *Lance-Setup.exe\r\nnot a line\n{}  short\n\n", "c".repeat(63));
        let sums = parseSums(&text);
        assert_eq!(sums, vec![(a.clone(), "Lance-1.1.0-portable.zip".to_string()), ("b".repeat(64), "Lance-Setup.exe".to_string())]);
        assert_eq!(setupSha(&sums, None).unwrap(), "b".repeat(64));
        assert_eq!(setupSha(&sums, Some(&format!("sha256:{}", "B".repeat(64)))).unwrap(), "b".repeat(64));
        assert_eq!(setupSha(&sums, Some("")).unwrap(), "b".repeat(64));
        assert_eq!(setupSha(&sums, Some(&format!("sha256:{a}"))).unwrap_err(), ShaError::DigestMismatch);
        assert_eq!(setupSha(&sums[..1], None).unwrap_err(), ShaError::Missing);
        assert!(parseSums(&format!("{a} Lance-Setup.exe\n")).is_empty());
    }
}
