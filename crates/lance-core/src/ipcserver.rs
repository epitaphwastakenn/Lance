use crate::i18n::{Lang, Msg};
use crate::util::{setThreadBelowNormal, wide};
use anyhow::{Result, anyhow};
use lance_ipc::{CalibrateParams, CheckWordsParams, ClipParams, Config, EnabledParams, ErrorEvent, Request, Response, SubscribeParams, events, methods};
use parking_lot::Mutex;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcess, INFINITE, OpenProcessToken, ResetEvent, SetEvent, WaitForMultipleObjects, WaitForSingleObject};
use windows::core::PWSTR;

pub const maxClients: u32 = 8;
pub const maxLineBytes: usize = 1024 * 1024;
pub const maxQueuedBytes: usize = 8 * 1024 * 1024;
pub const levelsQueueLimit: usize = 4;
pub const statusQueueLimit: usize = 32;
const pipeBufferBytes: u32 = 64 * 1024;
const readChunkBytes: usize = 16 * 1024;
const drainTimeout: Duration = Duration::from_millis(500);

pub type ApiResult = Result<Value, Msg>;

pub trait ApiHandler: Send + Sync + 'static {
    fn getStatus(&self) -> ApiResult;
    fn getConfig(&self) -> ApiResult;
    fn setConfig(&self, config: Config) -> ApiResult;
    fn listMonitors(&self) -> ApiResult;
    fn listAudioDevices(&self) -> ApiResult;
    fn listAudioApps(&self) -> ApiResult;
    fn clip(&self, params: ClipParams) -> ApiResult;
    fn startRecording(&self) -> ApiResult;
    fn stopRecording(&self) -> ApiResult;
    fn setBufferEnabled(&self, params: EnabledParams) -> ApiResult;
    fn setVoiceEnabled(&self, params: EnabledParams) -> ApiResult;
    fn voiceTest(&self, params: EnabledParams) -> ApiResult;
    fn voiceTestFrom(&self, params: EnabledParams, client: u64) -> ApiResult {
        let _ = client;
        self.voiceTest(params)
    }
    fn clientGone(&self, client: u64) {
        let _ = client;
    }
    fn calibrateWakeWord(&self, params: CalibrateParams) -> ApiResult;
    fn checkWords(&self, params: CheckWordsParams) -> ApiResult;
    fn shutdown(&self) -> ApiResult;
    fn getUpdate(&self) -> ApiResult {
        Err(Msg::new("ipc.notSupported").arg(methods::getUpdate))
    }
    fn checkUpdates(&self) -> ApiResult {
        Err(Msg::new("ipc.notSupported").arg(methods::checkUpdates))
    }
    fn installUpdate(&self) -> ApiResult {
        Err(Msg::new("ipc.notSupported").arg(methods::installUpdate))
    }
}

pub fn isLongMethod(method: &str) -> bool {
    matches!(method, methods::clip | methods::startRecording | methods::stopRecording | methods::calibrateWakeWord | methods::checkUpdates | methods::installUpdate)
}

fn parseParams<T: DeserializeOwned + Default>(params: Value) -> Result<T, Msg> {
    match params {
        Value::Null => Ok(T::default()),
        v => serde_json::from_value(v).map_err(|e| Msg::new("ipc.badParams").arg(e)),
    }
}

pub fn dispatch(handler: &dyn ApiHandler, method: &str, params: Value) -> ApiResult {
    dispatchFrom(handler, 0, method, params)
}

pub fn dispatchFrom(handler: &dyn ApiHandler, client: u64, method: &str, params: Value) -> ApiResult {
    match method {
        methods::getStatus => handler.getStatus(),
        methods::getConfig => handler.getConfig(),
        methods::setConfig => {
            if !params.is_object() {
                return Err(Msg::new("ipc.setConfigNeedsFull"));
            }
            let config: Config = serde_json::from_value(params).map_err(|e| Msg::new("config.invalid").arg(e))?;
            handler.setConfig(config)
        }
        methods::listMonitors => handler.listMonitors(),
        methods::listAudioDevices => handler.listAudioDevices(),
        methods::listAudioApps => handler.listAudioApps(),
        methods::clip => handler.clip(parseParams(params)?),
        methods::startRecording => handler.startRecording(),
        methods::stopRecording => handler.stopRecording(),
        methods::setBufferEnabled => handler.setBufferEnabled(parseParams(params)?),
        methods::setVoiceEnabled => handler.setVoiceEnabled(parseParams(params)?),
        methods::voiceTest => handler.voiceTestFrom(parseParams(params)?, client),
        methods::calibrateWakeWord => handler.calibrateWakeWord(parseParams(params)?),
        methods::checkWords => handler.checkWords(parseParams(params)?),
        methods::shutdown => handler.shutdown(),
        methods::getUpdate => handler.getUpdate(),
        methods::checkUpdates => handler.checkUpdates(),
        methods::installUpdate => handler.installUpdate(),
        _ => Err(Msg::new("ipc.unknownMethod").arg(method)),
    }
}

struct OwnedHandle(HANDLE);

unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl OwnedHandle {
    fn event(manualReset: bool) -> Result<Self> {
        let h = unsafe { CreateEventW(None, manualReset, false, None)? };
        Ok(Self(h))
    }

    fn set(&self) {
        unsafe {
            let _ = SetEvent(self.0);
        }
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Reply,
    Event,
    Status,
    Levels,
    Voice,
}

fn classOf(event: &str) -> Class {
    match event {
        events::status => Class::Status,
        events::levels => Class::Levels,
        events::voiceHeard => Class::Voice,
        _ => Class::Event,
    }
}

#[derive(Default)]
struct OutQueue {
    items: VecDeque<Arc<[u8]>>,
    bytes: usize,
    dropped: u64,
}

pub struct Client {
    id: u64,
    subscribed: AtomicBool,
    wantStatus: AtomicBool,
    wantLevels: AtomicBool,
    wantVoice: AtomicBool,
    dead: AtomicBool,
    queue: Mutex<OutQueue>,
    wake: OwnedHandle,
}

impl Client {
    fn wants(&self, class: Class) -> bool {
        if !self.subscribed.load(Ordering::Relaxed) {
            return class == Class::Reply;
        }
        match class {
            Class::Reply | Class::Event => true,
            Class::Status => self.wantStatus.load(Ordering::Relaxed),
            Class::Levels => self.wantLevels.load(Ordering::Relaxed),
            Class::Voice => self.wantVoice.load(Ordering::Relaxed),
        }
    }

    fn enqueue(&self, line: Arc<[u8]>, class: Class) -> bool {
        if self.dead.load(Ordering::Relaxed) {
            return false;
        }
        {
            let mut q = self.queue.lock();
            let limit = match class {
                Class::Levels => Some(levelsQueueLimit),
                Class::Status => Some(statusQueueLimit),
                _ => None,
            };
            if limit.is_some_and(|l| q.items.len() >= l) {
                q.dropped += 1;
                if q.dropped.is_power_of_two() {
                    log::warn!("cliente IPC {} lento: {} evento(s) descartado(s)", self.id, q.dropped);
                }
                return false;
            }
            if q.bytes + line.len() > maxQueuedBytes {
                drop(q);
                log::warn!("cliente IPC {} não lê a resposta; desconectando", self.id);
                self.dead.store(true, Ordering::Relaxed);
                self.wake.set();
                return false;
            }
            q.bytes += line.len();
            q.items.push_back(line);
        }
        self.wake.set();
        true
    }

    fn pop(&self) -> Option<Arc<[u8]>> {
        let mut q = self.queue.lock();
        let item = q.items.pop_front()?;
        q.bytes -= item.len();
        Some(item)
    }

    fn isEmpty(&self) -> bool {
        self.queue.lock().items.is_empty()
    }

    fn reply(&self, response: &Response) {
        match serde_json::to_vec(response) {
            Ok(mut v) => {
                v.push(b'\n');
                self.enqueue(v.into(), Class::Reply);
            }
            Err(e) => log::error!("falha ao serializar resposta: {e}"),
        }
    }

    fn queuedEvents(&self) -> usize {
        self.queue.lock().items.len()
    }
}

#[derive(Clone, Default)]
pub struct EventBus {
    clients: Arc<Mutex<Vec<Arc<Client>>>>,
    lang: Arc<AtomicU8>,
}

pub fn failure(id: u64, error: &Msg, lang: Lang) -> Response {
    Response::failure(id, error.text(lang), Some(error.code.to_string()), error.argTexts(lang))
}

pub fn eventLine<T: Serialize>(event: &str, data: &T) -> Option<Arc<[u8]>> {
    #[derive(Serialize)]
    struct Wire<'a, T: Serialize> {
        event: &'a str,
        data: &'a T,
    }
    match serde_json::to_vec(&Wire { event, data }) {
        Ok(mut v) => {
            v.push(b'\n');
            Some(v.into())
        }
        Err(e) => {
            log::error!("falha ao serializar evento {event}: {e}");
            None
        }
    }
}

impl EventBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn wants(&self, event: &str) -> bool {
        let class = classOf(event);
        self.clients.lock().iter().any(|c| c.wants(class))
    }

    pub fn clientCount(&self) -> usize {
        self.clients.lock().len()
    }

    pub fn emit<T: Serialize>(&self, event: &str, data: &T) -> usize {
        let class = classOf(event);
        let targets: Vec<Arc<Client>> = self.clients.lock().iter().filter(|c| c.wants(class)).cloned().collect();
        if targets.is_empty() {
            return 0;
        }
        let Some(line) = eventLine(event, data) else { return 0 };
        targets.iter().filter(|c| c.enqueue(line.clone(), class)).count()
    }

    pub fn setLang(&self, lang: Lang) {
        self.lang.store(lang.index(), Ordering::Release);
    }

    pub fn lang(&self) -> Lang {
        Lang::fromIndex(self.lang.load(Ordering::Acquire))
    }

    pub fn errorEvent(&self, error: &Msg) -> ErrorEvent {
        let lang = self.lang();
        ErrorEvent { message: error.text(lang), code: Some(error.code.to_string()), args: error.argTexts(lang) }
    }

    pub fn emitError(&self, error: &Msg) {
        self.emit(events::error, &self.errorEvent(error));
    }

    fn add(&self, client: Arc<Client>) {
        self.clients.lock().push(client);
    }

    fn remove(&self, id: u64) {
        self.clients.lock().retain(|c| c.id != id);
    }
}

pub fn currentUserSid() -> Result<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let token = OwnedHandle(token);
        let mut len = 0u32;
        let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut len);
        let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
        GetTokenInformation(token.0, TokenUser, Some(buf.as_mut_ptr().cast()), len, &mut len)?;
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text)?;
        let sid = text.to_string();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        Ok(sid?)
    }
}

pub fn pipeSddl(userSid: &str) -> String {
    format!("D:P(A;;GA;;;SY)(A;;GA;;;{userSid})S:(ML;;NWNR;;;ME)")
}

struct PipeSecurity(PSECURITY_DESCRIPTOR);

unsafe impl Send for PipeSecurity {}
unsafe impl Sync for PipeSecurity {}

impl PipeSecurity {
    fn new() -> Result<Self> {
        let sddl = wide(&pipeSddl(&currentUserSid()?));
        let mut sd = PSECURITY_DESCRIPTOR::default();
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.pcwstr(), SDDL_REVISION_1, &mut sd, None)? };
        Ok(Self(sd))
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: self.0.0, bInheritHandle: false.into() }
    }
}

impl Drop for PipeSecurity {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0.0)));
            }
        }
    }
}

struct Shared {
    handler: Arc<dyn ApiHandler>,
    security: PipeSecurity,
    bus: EventBus,
    stop: OwnedHandle,
    stopping: AtomicBool,
    nextClient: AtomicU64,
    connections: Mutex<Vec<JoinHandle<()>>>,
}

pub struct IpcServer {
    shared: Arc<Shared>,
    acceptThread: Option<JoinHandle<()>>,
    pipeName: String,
}

fn createInstance(name: &str, first: bool, security: &PipeSecurity) -> windows::core::Result<OwnedHandle> {
    let w = wide(name);
    let mut flags = PIPE_ACCESS_DUPLEX.0 | FILE_FLAG_OVERLAPPED.0;
    if first {
        flags |= FILE_FLAG_FIRST_PIPE_INSTANCE.0;
    }
    let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    let sa = security.attributes();
    let h = unsafe { CreateNamedPipeW(w.pcwstr(), FILE_FLAGS_AND_ATTRIBUTES(flags), mode, maxClients, pipeBufferBytes, pipeBufferBytes, 0, Some(&sa)) };
    if h.is_invalid() {
        return Err(windows::core::Error::from_thread());
    }
    Ok(OwnedHandle(h))
}

impl IpcServer {
    pub fn start(pipeName: &str, handler: Arc<dyn ApiHandler>, bus: EventBus) -> Result<Self> {
        let security = PipeSecurity::new().map_err(|e| anyhow!("couldn't build the pipe security: {e:#}"))?;
        let first = createInstance(pipeName, true, &security).map_err(|e| anyhow!("couldn't create the pipe {pipeName}: {e}"))?;
        let shared = Arc::new(Shared { handler, security, bus, stop: OwnedHandle::event(true)?, stopping: AtomicBool::new(false), nextClient: AtomicU64::new(1), connections: Mutex::new(Vec::new()) });
        let s = shared.clone();
        let name = pipeName.to_string();
        let acceptThread = std::thread::Builder::new().name("lance-ipc-accept".into()).spawn(move || acceptLoop(s, name, first))?;
        log::info!("servidor IPC ouvindo em {pipeName}");
        Ok(Self { shared, acceptThread: Some(acceptThread), pipeName: pipeName.to_string() })
    }

    pub fn bus(&self) -> EventBus {
        self.shared.bus.clone()
    }

    pub fn pipeName(&self) -> &str {
        &self.pipeName
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        let Some(t) = self.acceptThread.take() else { return };
        self.shared.stopping.store(true, Ordering::SeqCst);
        self.shared.stop.set();
        let _ = t.join();
        let handles: Vec<JoinHandle<()>> = std::mem::take(&mut *self.shared.connections.lock());
        for h in handles {
            let _ = h.join();
        }
        log::info!("servidor IPC parado");
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn cancelAndWait(pipe: &OwnedHandle, ov: &OVERLAPPED) {
    unsafe {
        let _ = CancelIoEx(pipe.0, Some(ov));
        let mut n = 0u32;
        let _ = GetOverlappedResult(pipe.0, ov, &mut n, true);
    }
}

fn acceptLoop(shared: Arc<Shared>, name: String, first: OwnedHandle) {
    setThreadBelowNormal();
    let connectEvent = match OwnedHandle::event(true) {
        Ok(e) => e,
        Err(e) => {
            log::error!("IPC: CreateEventW falhou: {e}");
            return;
        }
    };
    let mut pending = Some(first);
    loop {
        if shared.stopping.load(Ordering::SeqCst) {
            break;
        }
        let pipe = match pending.take() {
            Some(p) => p,
            None => match createInstance(&name, false, &shared.security) {
                Ok(p) => p,
                Err(e) => {
                    if e.code() != ERROR_PIPE_BUSY.to_hresult() {
                        log::warn!("IPC: CreateNamedPipeW falhou: {e}");
                    }
                    if unsafe { WaitForSingleObject(shared.stop.0, 250) } != WAIT_TIMEOUT {
                        break;
                    }
                    continue;
                }
            },
        };
        let mut ov = OVERLAPPED { hEvent: connectEvent.0, ..Default::default() };
        let connected = match unsafe { ConnectNamedPipe(pipe.0, Some(&mut ov)) } {
            Ok(()) => true,
            Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => true,
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                let handles = [shared.stop.0, connectEvent.0];
                let r = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                if r == WAIT_OBJECT_0 {
                    cancelAndWait(&pipe, &ov);
                    break;
                }
                let mut n = 0u32;
                unsafe { GetOverlappedResult(pipe.0, &ov, &mut n, false) }.is_ok()
            }
            Err(e) => {
                log::warn!("IPC: ConnectNamedPipe falhou: {e}");
                false
            }
        };
        unsafe {
            let _ = ResetEvent(connectEvent.0);
        }
        if !connected {
            continue;
        }
        pending = createInstance(&name, false, &shared.security).ok();
        let id = shared.nextClient.fetch_add(1, Ordering::Relaxed);
        let s = shared.clone();
        match std::thread::Builder::new().name(format!("lance-ipc-{id}")).spawn(move || connectionLoop(s, pipe, id)) {
            Ok(h) => {
                let mut list = shared.connections.lock();
                list.retain(|t| !t.is_finished());
                list.push(h);
            }
            Err(e) => log::error!("IPC: não foi possível criar thread: {e}"),
        }
    }
}

struct Connection {
    shared: Arc<Shared>,
    client: Arc<Client>,
    line: Vec<u8>,
}

impl Connection {
    fn handleBytes(&mut self, bytes: &[u8]) -> bool {
        let mut rest = bytes;
        while let Some(pos) = rest.iter().position(|&b| b == b'\n') {
            self.line.extend_from_slice(&rest[..pos]);
            rest = &rest[pos + 1..];
            let line = std::mem::take(&mut self.line);
            self.handleLine(&line);
            self.line = line;
            self.line.clear();
        }
        self.line.extend_from_slice(rest);
        if self.line.len() > maxLineBytes {
            log::warn!("cliente IPC {} enviou linha grande demais; desconectando", self.client.id);
            return false;
        }
        true
    }

    fn handleLine(&mut self, raw: &[u8]) {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if raw.iter().all(|b| b.is_ascii_whitespace()) {
            return;
        }
        let request: Request = match serde_json::from_slice(raw) {
            Ok(r) => r,
            Err(e) => {
                let id = serde_json::from_slice::<Value>(raw).ok().and_then(|v| v.get("id").and_then(|i| i.as_u64())).unwrap_or(0);
                self.client.reply(&failure(id, &Msg::new("ipc.badRequest").arg(e), self.shared.bus.lang()));
                return;
            }
        };
        if request.method == methods::subscribe {
            self.subscribe(request);
            return;
        }
        if isLongMethod(&request.method) {
            let handler = self.shared.handler.clone();
            let client = self.client.clone();
            let bus = self.shared.bus.clone();
            let id = client.id;
            let spawned = std::thread::Builder::new().name(format!("lance-ipc-req-{}", request.method)).spawn(move || {
                let response = run(&*handler, request, id, &bus);
                client.reply(&response);
            });
            if let Err(e) = spawned {
                log::error!("IPC: não foi possível criar thread de requisição: {e}");
            }
            return;
        }
        let response = run(&*self.shared.handler, request, self.client.id, &self.shared.bus);
        self.client.reply(&response);
    }

    fn subscribe(&mut self, request: Request) {
        let params: SubscribeParams = match parseParams(request.params) {
            Ok(p) => p,
            Err(e) => {
                self.client.reply(&failure(request.id, &e, self.shared.bus.lang()));
                return;
            }
        };
        let c = &self.client;
        c.wantStatus.store(params.status, Ordering::Relaxed);
        c.wantLevels.store(params.levels, Ordering::Relaxed);
        c.wantVoice.store(params.voice, Ordering::Relaxed);
        c.subscribed.store(true, Ordering::Relaxed);
        c.reply(&Response::success(request.id, Value::Null));
        if params.status {
            if let Ok(status) = self.shared.handler.getStatus() {
                if let Some(line) = eventLine(events::status, &status) {
                    c.enqueue(line, Class::Status);
                }
            }
        }
    }
}

fn run(handler: &dyn ApiHandler, request: Request, client: u64, bus: &EventBus) -> Response {
    let started = Instant::now();
    let method = request.method.clone();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dispatchFrom(handler, client, &request.method, request.params)));
    let result = result.unwrap_or_else(|_| Err(Msg::new("core.panic")));
    let elapsed = started.elapsed();
    if elapsed > Duration::from_millis(250) {
        log::info!("IPC {method} levou {} ms", elapsed.as_millis());
    }
    match result {
        Ok(v) => Response::success(request.id, v),
        Err(e) => {
            if method != methods::clip && method != methods::stopRecording {
                log::info!("IPC {method}: {e}");
            }
            failure(request.id, &e, bus.lang())
        }
    }
}

struct Io {
    pipe: OwnedHandle,
    readEvent: OwnedHandle,
    writeEvent: OwnedHandle,
    readOv: Box<OVERLAPPED>,
    writeOv: Box<OVERLAPPED>,
    readBuf: Box<[u8]>,
    writing: Option<(Arc<[u8]>, usize)>,
    reading: bool,
}

impl Io {
    fn startRead(&mut self) -> bool {
        let r = unsafe { ReadFile(self.pipe.0, Some(&mut self.readBuf), None, Some(&mut *self.readOv)) };
        self.reading = match r {
            Ok(()) => true,
            Err(e) => e.code() == ERROR_IO_PENDING.to_hresult(),
        };
        if !self.reading {
            unsafe {
                let _ = ResetEvent(self.readEvent.0);
            }
        }
        self.reading
    }

    fn finishRead(&mut self) -> Option<usize> {
        let mut n = 0u32;
        let r = unsafe { GetOverlappedResult(self.pipe.0, &*self.readOv, &mut n, false) };
        self.reading = false;
        unsafe {
            let _ = ResetEvent(self.readEvent.0);
        }
        r.ok().map(|_| n as usize)
    }

    fn startWrite(&mut self, item: Arc<[u8]>, done: usize) -> bool {
        let r = unsafe { WriteFile(self.pipe.0, Some(&item[done..]), None, Some(&mut *self.writeOv)) };
        let ok = match r {
            Ok(()) => true,
            Err(e) => e.code() == ERROR_IO_PENDING.to_hresult(),
        };
        if ok {
            self.writing = Some((item, done));
        } else {
            unsafe {
                let _ = ResetEvent(self.writeEvent.0);
            }
        }
        ok
    }

    fn finishWrite(&mut self) -> bool {
        let mut n = 0u32;
        let r = unsafe { GetOverlappedResult(self.pipe.0, &*self.writeOv, &mut n, false) };
        unsafe {
            let _ = ResetEvent(self.writeEvent.0);
        }
        let Some((item, done)) = self.writing.take() else { return true };
        if r.is_err() {
            return false;
        }
        let done = done + n as usize;
        if done < item.len() {
            return self.startWrite(item, done);
        }
        true
    }

    fn cancelAll(&mut self) {
        if self.reading {
            cancelAndWait(&self.pipe, &self.readOv);
            self.reading = false;
        }
        if self.writing.take().is_some() {
            cancelAndWait(&self.pipe, &self.writeOv);
        }
        unsafe {
            let _ = ResetEvent(self.readEvent.0);
            let _ = ResetEvent(self.writeEvent.0);
        }
    }
}

impl Drop for Io {
    fn drop(&mut self) {
        self.cancelAll();
    }
}

enum Signal {
    Stop,
    Read,
    Wake,
    Write,
    Timeout,
}

fn connectionLoop(shared: Arc<Shared>, pipe: OwnedHandle, id: u64) {
    setThreadBelowNormal();
    let (readEvent, writeEvent, wake) = match (OwnedHandle::event(true), OwnedHandle::event(true), OwnedHandle::event(false)) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        _ => {
            log::error!("IPC: CreateEventW falhou");
            return;
        }
    };
    let client = Arc::new(Client {
        id,
        subscribed: AtomicBool::new(false),
        wantStatus: AtomicBool::new(false),
        wantLevels: AtomicBool::new(false),
        wantVoice: AtomicBool::new(false),
        dead: AtomicBool::new(false),
        queue: Mutex::new(OutQueue::default()),
        wake,
    });
    shared.bus.add(client.clone());
    log::info!("cliente IPC {id} conectado");
    let mut conn = Connection { shared: shared.clone(), client: client.clone(), line: Vec::with_capacity(1024) };
    let readOv = Box::new(OVERLAPPED { hEvent: readEvent.0, ..Default::default() });
    let writeOv = Box::new(OVERLAPPED { hEvent: writeEvent.0, ..Default::default() });
    let mut io = Io { pipe, readEvent, writeEvent, readOv, writeOv, readBuf: vec![0u8; readChunkBytes].into_boxed_slice(), writing: None, reading: false };
    let mut drainUntil: Option<Instant> = None;
    io.startRead();
    loop {
        if client.dead.load(Ordering::Relaxed) {
            break;
        }
        if io.writing.is_none() {
            if let Some(item) = client.pop() {
                if !io.startWrite(item, 0) {
                    break;
                }
            }
        }
        let signal = match drainUntil {
            Some(deadline) => {
                if io.writing.is_none() && client.isEmpty() {
                    break;
                }
                let left = deadline.saturating_duration_since(Instant::now()).as_millis() as u32;
                if left == 0 {
                    break;
                }
                let handles = [io.writeEvent.0, client.wake.0];
                let r = unsafe { WaitForMultipleObjects(&handles, false, left) };
                match r.0.wrapping_sub(WAIT_OBJECT_0.0) {
                    0 => Signal::Write,
                    1 => Signal::Wake,
                    _ if r == WAIT_TIMEOUT => Signal::Timeout,
                    _ => break,
                }
            }
            None => {
                if !io.reading {
                    break;
                }
                let handles = [shared.stop.0, io.readEvent.0, client.wake.0, io.writeEvent.0];
                let r = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                match r.0.wrapping_sub(WAIT_OBJECT_0.0) {
                    0 => Signal::Stop,
                    1 => Signal::Read,
                    2 => Signal::Wake,
                    3 => Signal::Write,
                    _ => break,
                }
            }
        };
        match signal {
            Signal::Stop => {
                drainUntil = Some(Instant::now() + drainTimeout);
                if io.reading {
                    cancelAndWait(&io.pipe, &io.readOv);
                    io.reading = false;
                    unsafe {
                        let _ = ResetEvent(io.readEvent.0);
                    }
                }
            }
            Signal::Read => {
                let Some(n) = io.finishRead() else { break };
                if !conn.handleBytes(&io.readBuf[..n]) {
                    break;
                }
                if !io.startRead() {
                    break;
                }
            }
            Signal::Write => {
                if !io.finishWrite() {
                    break;
                }
            }
            Signal::Wake | Signal::Timeout => {}
        }
    }
    io.cancelAll();
    client.dead.store(true, Ordering::Relaxed);
    shared.bus.remove(id);
    drop(io);
    let gone = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| shared.handler.clientGone(id)));
    if gone.is_err() {
        log::error!("IPC: falha ao liberar o cliente {id}");
    }
    log::info!("cliente IPC {id} desconectado");
}

pub fn queuedFor(bus: &EventBus) -> Vec<usize> {
    bus.clients.lock().iter().map(|c| c.queuedEvents()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn testClient(id: u64) -> Arc<Client> {
        Arc::new(Client {
            id,
            subscribed: AtomicBool::new(true),
            wantStatus: AtomicBool::new(true),
            wantLevels: AtomicBool::new(true),
            wantVoice: AtomicBool::new(false),
            dead: AtomicBool::new(false),
            queue: Mutex::new(OutQueue::default()),
            wake: OwnedHandle::event(false).unwrap(),
        })
    }

    #[test]
    fn slowClientDropsLevelsFirst() {
        let bus = EventBus::new();
        let c = testClient(1);
        bus.add(c.clone());
        for _ in 0..10 {
            bus.emit(events::levels, &serde_json::json!({ "tracks": [] }));
        }
        assert_eq!(c.queuedEvents(), levelsQueueLimit);
        for _ in 0..40 {
            bus.emit(events::status, &serde_json::json!({ "state": "running" }));
        }
        assert_eq!(c.queuedEvents(), statusQueueLimit);
        for _ in 0..10 {
            bus.emit(events::clipSaved, &serde_json::json!({ "path": "x" }));
        }
        assert_eq!(c.queuedEvents(), statusQueueLimit + 10);
        assert_eq!(bus.emit(events::voiceHeard, &serde_json::json!({})), 0);
        let big = "x".repeat(maxQueuedBytes);
        bus.emit(events::clipSaved, &serde_json::json!({ "path": big }));
        assert!(c.dead.load(Ordering::Relaxed));
    }

    #[test]
    fn unsubscribedClientGetsOnlyReplies() {
        let bus = EventBus::new();
        let c = testClient(2);
        c.subscribed.store(false, Ordering::Relaxed);
        bus.add(c.clone());
        assert!(!bus.wants(events::status));
        assert_eq!(bus.emit(events::configChanged, &Value::Null), 0);
        c.reply(&Response::success(1, Value::Null));
        assert_eq!(c.queuedEvents(), 1);
        let line = c.pop().unwrap();
        assert_eq!(&line[..], b"{\"id\":1,\"ok\":true,\"result\":null}\n");
    }

    fn sddlOf(pipe: &OwnedHandle) -> String {
        use windows::Win32::Foundation::ERROR_SUCCESS;
        use windows::Win32::Security::Authorization::{ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SE_KERNEL_OBJECT};
        use windows::Win32::Security::{DACL_SECURITY_INFORMATION, LABEL_SECURITY_INFORMATION};
        let info = DACL_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION;
        unsafe {
            let mut sd = PSECURITY_DESCRIPTOR::default();
            assert_eq!(GetSecurityInfo(pipe.0, SE_KERNEL_OBJECT, info, None, None, None, None, Some(&mut sd)), ERROR_SUCCESS);
            let mut text = PWSTR::null();
            ConvertSecurityDescriptorToStringSecurityDescriptorW(sd, SDDL_REVISION_1, info, &mut text, None).unwrap();
            let sddl = text.to_string().unwrap();
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            let _ = LocalFree(Some(HLOCAL(sd.0)));
            sddl
        }
    }

    fn openAtLowIntegrity(name: &str, write: bool) -> std::io::Result<std::fs::File> {
        use windows::Win32::Security::Authorization::ConvertStringSidToSidW;
        use windows::Win32::Security::{DuplicateTokenEx, GetLengthSid, PSID, SID_AND_ATTRIBUTES, SecurityImpersonation, SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_ALL_ACCESS, TOKEN_DUPLICATE, TOKEN_IMPERSONATE, TOKEN_MANDATORY_LABEL, TokenImpersonation, TokenIntegrityLevel};
        use windows::Win32::System::Threading::SetThreadToken;
        let name = name.to_string();
        std::thread::spawn(move || unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_IMPERSONATE | TOKEN_ADJUST_DEFAULT, &mut token).unwrap();
            let token = OwnedHandle(token);
            let mut dup = HANDLE::default();
            DuplicateTokenEx(token.0, TOKEN_ALL_ACCESS, None, SecurityImpersonation, TokenImpersonation, &mut dup).unwrap();
            let dup = OwnedHandle(dup);
            let mut sid = PSID::default();
            ConvertStringSidToSidW(windows::core::w!("S-1-16-4096"), &mut sid).unwrap();
            let label = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: sid, Attributes: 0x20 } };
            SetTokenInformation(dup.0, TokenIntegrityLevel, (&raw const label).cast(), size_of::<TOKEN_MANDATORY_LABEL>() as u32 + GetLengthSid(sid)).unwrap();
            SetThreadToken(None, Some(dup.0)).unwrap();
            let r = std::fs::OpenOptions::new().read(true).write(write).open(&name);
            SetThreadToken(None, None).unwrap();
            let _ = LocalFree(Some(HLOCAL(sid.0)));
            r
        })
        .join()
        .unwrap()
    }

    #[test]
    fn pipeIsPrivateToTheUserAtMediumIntegrity() {
        let security = PipeSecurity::new().unwrap();
        let name = format!(r"\\.\pipe\lance-sddl-test-{}", std::process::id());
        let pipe = createInstance(&name, true, &security).unwrap();
        let sddl = sddlOf(&pipe);
        assert!(!sddl.contains(";WD)") && !sddl.contains(";AN)"), "{sddl}");
        assert!(sddl.contains(&currentUserSid().unwrap()), "{sddl}");
        assert!(sddl.contains("NWNR") && sddl.contains(";ME)"), "{sddl}");
        let low = openAtLowIntegrity(&name, false);
        assert!(low.is_err(), "processo de integridade baixa abriu o pipe para leitura");
        let open = std::fs::OpenOptions::new().read(true).write(true).open(&name);
        assert!(open.is_ok(), "{open:?}");
        let loose = format!(r"\\.\pipe\lance-sddl-loose-{}", std::process::id());
        let w = wide(&loose);
        let h = unsafe { CreateNamedPipeW(w.pcwstr(), FILE_FLAGS_AND_ATTRIBUTES(PIPE_ACCESS_DUPLEX.0), PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 4096, 4096, 0, None) };
        let _loose = OwnedHandle(h);
        assert!(openAtLowIntegrity(&loose, false).is_ok(), "o teste de integridade baixa não reproduz o acesso padrão");
        assert!(openAtLowIntegrity(&loose, true).is_err());
    }

    #[test]
    fn errorsFollowTheBusLanguage() {
        let bus = EventBus::new();
        assert_eq!(bus.lang(), Lang::En);
        let c = testClient(3);
        bus.add(c.clone());
        let m = Msg::new("hotkey.inUse").arg("Alt+F10");
        bus.emitError(&m);
        bus.setLang(Lang::PtBr);
        bus.emitError(&m);
        let en: Value = serde_json::from_slice(&c.pop().unwrap()).unwrap();
        let pt: Value = serde_json::from_slice(&c.pop().unwrap()).unwrap();
        assert_eq!(en["data"]["message"], "Shortcut Alt+F10 is already used by another program");
        assert_eq!(pt["data"]["message"], "O atalho Alt+F10 já está em uso por outro programa");
        assert_eq!(pt["data"]["code"], "hotkey.inUse");
        assert_eq!(pt["data"]["args"], serde_json::json!(["Alt+F10"]));
        let r = failure(4, &Msg::new("ipc.unknownMethod").arg("x"), Lang::En);
        assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"id":4,"ok":false,"result":null,"error":"Unknown method: x","errorCode":"ipc.unknownMethod","errorArgs":["x"]}"#);
        let e = dispatch(&Dummy, "naoExiste", Value::Null).unwrap_err();
        assert_eq!(e, Msg::new("ipc.unknownMethod").arg("naoExiste"));
        assert_eq!(dispatch(&Dummy, methods::setConfig, Value::Null).unwrap_err().code, "ipc.setConfigNeedsFull");
        assert_eq!(dispatch(&Dummy, methods::setConfig, serde_json::json!({ "video": { "fps": "x" } })).unwrap_err().code, "config.invalid");
        assert_eq!(dispatch(&Dummy, methods::clip, serde_json::json!({ "seconds": "x" })).unwrap_err().code, "ipc.badParams");
    }

    struct Dummy;

    impl ApiHandler for Dummy {
        fn getStatus(&self) -> ApiResult { Ok(Value::Null) }
        fn getConfig(&self) -> ApiResult { Ok(Value::Null) }
        fn setConfig(&self, _: Config) -> ApiResult { Ok(Value::Null) }
        fn listMonitors(&self) -> ApiResult { Ok(Value::Null) }
        fn listAudioDevices(&self) -> ApiResult { Ok(Value::Null) }
        fn listAudioApps(&self) -> ApiResult { Ok(Value::Null) }
        fn clip(&self, _: ClipParams) -> ApiResult { Ok(Value::Null) }
        fn startRecording(&self) -> ApiResult { Ok(Value::Null) }
        fn stopRecording(&self) -> ApiResult { Ok(Value::Null) }
        fn setBufferEnabled(&self, _: EnabledParams) -> ApiResult { Ok(Value::Null) }
        fn setVoiceEnabled(&self, _: EnabledParams) -> ApiResult { Ok(Value::Null) }
        fn voiceTest(&self, _: EnabledParams) -> ApiResult { Ok(Value::Null) }
        fn calibrateWakeWord(&self, _: CalibrateParams) -> ApiResult { Ok(Value::Null) }
        fn checkWords(&self, _: CheckWordsParams) -> ApiResult { Ok(Value::Null) }
        fn shutdown(&self) -> ApiResult { Ok(Value::Null) }
    }

    #[test]
    fn eventLineFraming() {
        let l = eventLine(events::levels, &serde_json::json!({ "a": "b\nc" })).unwrap();
        assert_eq!(&l[..], b"{\"event\":\"levels\",\"data\":{\"a\":\"b\\nc\"}}\n");
        assert_eq!(l.iter().filter(|&&b| b == b'\n').count(), 1);
    }
}
