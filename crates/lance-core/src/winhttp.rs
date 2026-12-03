use anyhow::{Result, anyhow, bail};
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_DECOMPRESSION_FLAG_DEFLATE, WINHTTP_DECOMPRESSION_FLAG_GZIP, WINHTTP_DISABLE_COOKIES,
    WINHTTP_FLAG_SECURE, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_DECOMPRESSION, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_CUSTOM, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
    WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
};
use windows::core::PCWSTR;

pub const userAgent: &str = "Lance-Updater";
const maxRedirects: usize = 5;
const noProxy: WINHTTP_ACCESS_TYPE = WINHTTP_ACCESS_TYPE(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    pub fn parse(text: &str) -> Result<Url, String> {
        let text = text.trim();
        let (scheme, rest) = text.split_once("://").ok_or_else(|| format!("not an absolute URL: {text}"))?;
        let scheme = scheme.to_ascii_lowercase();
        if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.') {
            return Err(format!("bad scheme in {text}"));
        }
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(end);
        if authority.contains('@') {
            return Err(format!("credentials in URL {text}"));
        }
        let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
            let close = v6.find(']').ok_or_else(|| format!("bad host in {text}"))?;
            let host = format!("[{}]", &v6[..close].to_ascii_lowercase());
            let after = &v6[close + 1..];
            let port = if after.is_empty() { None } else { Some(after.strip_prefix(':').ok_or_else(|| format!("bad port in {text}"))?) };
            (host, port)
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h.to_ascii_lowercase(), Some(p)),
                None => (authority.to_ascii_lowercase(), None),
            }
        };
        if host.is_empty() || host == "[]" || (!host.starts_with('[') && !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')) {
            return Err(format!("bad host in {text}"));
        }
        let port = match port {
            None => match scheme.as_str() {
                "https" => 443,
                "http" => 80,
                _ => 0,
            },
            Some(p) => p.parse::<u16>().ok().filter(|&p| p > 0).ok_or_else(|| format!("bad port in {text}"))?,
        };
        let tail = tail.split('#').next().unwrap_or("");
        let path = if tail.starts_with('/') { tail.to_string() } else { format!("/{tail}") };
        Ok(Url { scheme, host, port, path })
    }

    pub fn origin(&self) -> String {
        let default = (self.scheme == "https" && self.port == 443) || (self.scheme == "http" && self.port == 80);
        if default { format!("{}://{}", self.scheme, self.host) } else { format!("{}://{}:{}", self.scheme, self.host, self.port) }
    }

    pub fn text(&self) -> String {
        format!("{}{}", self.origin(), self.path)
    }

    pub fn resolve(&self, location: &str) -> Result<Url, String> {
        let location = location.trim();
        let hasScheme = location.split_once("://").is_some_and(|(s, _)| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.'));
        if hasScheme {
            return Url::parse(location);
        }
        if let Some(rest) = location.strip_prefix("//") {
            return Url::parse(&format!("{}://{rest}", self.scheme));
        }
        if location.starts_with('/') {
            return Url::parse(&format!("{}{location}", self.origin()));
        }
        let path = self.path.split('?').next().unwrap_or("/");
        let dir = &path[..path.rfind('/').map_or(0, |i| i + 1)];
        Url::parse(&format!("{}{dir}{location}", self.origin()))
    }

    pub fn isLoopback(&self) -> bool {
        matches!(self.host.as_str(), "127.0.0.1" | "localhost" | "[::1]")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UrlPolicy {
    pub origins: Vec<String>,
    pub hostSuffixes: Vec<String>,
    pub allowLoopbackHttp: bool,
}

impl UrlPolicy {
    pub fn github() -> Self {
        Self { origins: vec!["https://api.github.com".into(), "https://github.com".into()], hostSuffixes: vec![".githubusercontent.com".into()], allowLoopbackHttp: false }
    }

    pub fn only(origin: &str) -> Self {
        let o = Url::parse(origin).map(|u| u.origin()).unwrap_or_else(|_| origin.to_string());
        Self { origins: vec![o], hostSuffixes: Vec::new(), allowLoopbackHttp: true }
    }

    pub fn check(&self, text: &str) -> Result<Url, String> {
        let url = Url::parse(text)?;
        let schemeOk = url.scheme == "https" || (url.scheme == "http" && self.allowLoopbackHttp && url.isLoopback());
        if !schemeOk {
            return Err(format!("scheme {} not allowed for {}", url.scheme, url.host));
        }
        let byOrigin = self.origins.iter().filter_map(|o| Url::parse(o).ok()).any(|o| o.scheme == url.scheme && o.host == url.host && o.port == url.port);
        let bySuffix = url.scheme == "https" && url.port == 443 && self.hostSuffixes.iter().any(|s| {
            let s = s.trim().to_ascii_lowercase();
            let s = if s.starts_with('.') { s } else { format!(".{s}") };
            s.len() > 1 && url.host.len() > s.len() && url.host.ends_with(&s)
        });
        if byOrigin || bySuffix { Ok(url) } else { Err(format!("host {} not allowed", url.host)) }
    }
}

pub struct Handle(*mut c_void);

unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}

impl Handle {
    fn new(raw: *mut c_void, what: &str) -> Result<Handle> {
        if raw.is_null() {
            bail!("{what} failed: {}", windows::core::Error::from_thread());
        }
        Ok(Handle(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn wideText(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn setU32(handle: *mut c_void, option: u32, value: u32) -> windows::core::Result<()> {
    let bytes = value.to_le_bytes();
    unsafe { WinHttpSetOption(Some(handle as *const c_void), option, Some(&bytes)) }
}

pub struct Http {
    session: Arc<Handle>,
    policy: UrlPolicy,
    cancel: Arc<AtomicBool>,
}

pub struct Response {
    pub status: u16,
    pub finalUrl: String,
    request: Handle,
    _connect: Handle,
    cancel: Arc<AtomicBool>,
    _session: Arc<Handle>,
}

fn openSession(access: WINHTTP_ACCESS_TYPE) -> *mut c_void {
    let agent = wideText(userAgent);
    unsafe { WinHttpOpen(PCWSTR(agent.as_ptr()), access, PCWSTR::null(), PCWSTR::null(), 0) }
}

impl Http {
    pub fn new(policy: UrlPolicy, cancel: Arc<AtomicBool>) -> Result<Self> {
        let raw = if policy.allowLoopbackHttp {
            openSession(noProxy)
        } else {
            let first = openSession(WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY);
            if first.is_null() { openSession(WINHTTP_ACCESS_TYPE_DEFAULT_PROXY) } else { first }
        };
        let session = Handle::new(raw, "WinHttpOpen")?;
        unsafe {
            WinHttpSetTimeouts(session.0, 15_000, 15_000, 30_000, 30_000)?;
        }
        setU32(session.0, WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER)?;
        setU32(session.0, WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES).ok();
        if setU32(session.0, WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3).is_err() {
            setU32(session.0, WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2)?;
        }
        Ok(Self { session: Arc::new(session), policy, cancel })
    }

    pub fn policy(&self) -> &UrlPolicy {
        &self.policy
    }

    pub fn abort(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    fn cancelled(&self) -> Result<()> {
        if self.cancel.load(Ordering::Acquire) { Err(anyhow!("cancelled")) } else { Ok(()) }
    }

    pub fn get(&self, url: &str, headers: &[(&str, &str)], decompress: bool) -> Result<Response> {
        let mut current = self.policy.check(url).map_err(|e| anyhow!("blocked URL: {e}"))?;
        for hop in 0..=maxRedirects {
            self.cancelled()?;
            let response = self.once(&current, headers, decompress)?;
            if !matches!(response.status, 301 | 302 | 303 | 307 | 308) {
                return Ok(response);
            }
            let location = response.header("Location").ok_or_else(|| anyhow!("redirect {} without Location", response.status))?;
            drop(response);
            if hop == maxRedirects {
                break;
            }
            let next = current.resolve(&location).map_err(|e| anyhow!("bad redirect: {e}"))?;
            current = self.policy.check(&next.text()).map_err(|_| anyhow!("blocked redirect to {}", next.host))?;
        }
        bail!("too many redirects")
    }

    fn once(&self, url: &Url, headers: &[(&str, &str)], decompress: bool) -> Result<Response> {
        let host = wideText(url.host.trim_start_matches('[').trim_end_matches(']'));
        let connect = Handle::new(unsafe { WinHttpConnect(self.session.0, PCWSTR(host.as_ptr()), url.port, 0) }, "WinHttpConnect")?;
        let verb = wideText("GET");
        let path = wideText(&url.path);
        let flags = if url.scheme == "https" { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle::new(unsafe { WinHttpOpenRequest(connect.0, PCWSTR(verb.as_ptr()), PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags) }, "WinHttpOpenRequest")?;
        if decompress {
            setU32(request.0, WINHTTP_OPTION_DECOMPRESSION, WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE).ok();
        }
        let mut block = String::new();
        for (name, value) in headers {
            let n = name.trim();
            if n.is_empty() || n.eq_ignore_ascii_case("user-agent") || n.eq_ignore_ascii_case("authorization") || n.eq_ignore_ascii_case("cookie") || value.contains(['\r', '\n']) {
                continue;
            }
            block.push_str(&format!("{n}: {value}\r\n"));
        }
        let wideHeaders: Vec<u16> = block.encode_utf16().collect();
        self.cancelled()?;
        unsafe {
            WinHttpSendRequest(request.0, (!wideHeaders.is_empty()).then_some(wideHeaders.as_slice()), None, 0, 0, 0).map_err(|e| anyhow!("request to {} failed: {e}", url.host))?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|e| anyhow!("no response from {}: {e}", url.host))?;
        }
        let mut status = 0u32;
        let mut len = 4u32;
        unsafe {
            WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut status as *mut u32 as *mut c_void), &mut len, std::ptr::null_mut())?;
        }
        Ok(Response { status: status as u16, finalUrl: url.text(), request, _connect: connect, cancel: self.cancel.clone(), _session: self.session.clone() })
    }
}

impl Response {
    pub fn header(&self, name: &str) -> Option<String> {
        let wname = wideText(name);
        let mut len = 0u32;
        unsafe {
            let _ = WinHttpQueryHeaders(self.request.0, WINHTTP_QUERY_CUSTOM, PCWSTR(wname.as_ptr()), None, &mut len, std::ptr::null_mut());
        }
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize / 2 + 1];
        let mut size = (buf.len() * 2) as u32;
        unsafe {
            WinHttpQueryHeaders(self.request.0, WINHTTP_QUERY_CUSTOM, PCWSTR(wname.as_ptr()), Some(buf.as_mut_ptr() as *mut c_void), &mut size, std::ptr::null_mut()).ok()?;
        }
        let chars = (size as usize / 2).min(buf.len());
        Some(String::from_utf16_lossy(&buf[..chars]).trim_end_matches('\0').trim().to_string())
    }

    pub fn contentLength(&self) -> Option<u64> {
        self.header("Content-Length").and_then(|v| v.trim().parse().ok())
    }

    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        if self.cancel.load(Ordering::Acquire) {
            bail!("cancelled");
        }
        if buf.is_empty() {
            return Ok(0);
        }
        let mut got = 0u32;
        let want = buf.len().min(u32::MAX as usize) as u32;
        unsafe {
            WinHttpReadData(self.request.0, buf.as_mut_ptr() as *mut c_void, want, &mut got).map_err(|e| anyhow!("read failed: {e}"))?;
        }
        Ok(got as usize)
    }

    pub fn readToEnd(&mut self, limit: usize) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let n = self.read(&mut chunk)?;
            if n == 0 {
                return Ok(out);
            }
            if out.len() + n > limit {
                bail!("response larger than {limit} bytes");
            }
            out.extend_from_slice(&chunk[..n]);
        }
    }
}
