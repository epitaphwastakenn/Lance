use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, anyhow, bail};
use serde_json::json;
use windows::Win32::Foundation::{CloseHandle, DXGI_STATUS_OCCLUDED, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows::Win32::System::Threading::{AttachThreadInput, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, GetCurrentThreadId, INFINITE, SetWaitableTimer, TIMER_ALL_ACCESS, WaitForSingleObject};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCSTR, PCWSTR, s, w};

static quitRequested: AtomicBool = AtomicBool::new(false);

const cpuProfileLoad: u32 = 8;
const cpuProfileWork: u32 = 800_000;

const shaderSource: &str = r#"
cbuffer Params : register(b0) { float time; uint iterations; float2 resolution; float brightness; float3 pad; };
float4 vsMain(uint id : SV_VertexID) : SV_Position { float2 uv = float2((id << 1) & 2, id & 2); return float4(uv * float2(2, -2) + float2(-1, 1), 0, 1); }
float4 psMain(float4 pos : SV_Position) : SV_Target {
    float2 p = (pos.xy / resolution) * 2.0 - 1.0;
    p.x *= resolution.x / resolution.y;
    float2 z = p;
    float3 c = 0;
    [loop] for (uint i = 0; i < iterations; i++) {
        z = float2(sin(z.x * 1.7 + time) + cos(z.y * 1.3 - time * 0.7), cos(z.x * 1.1 - time * 0.5) - sin(z.y * 1.9 + time * 0.3)) * 0.8 + p;
        c += 0.5 + 0.5 * cos(float3(0, 2, 4) + z.x + i * 0.1);
    }
    return float4(c / max(iterations, 1) * brightness, 1);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Params {
    time: f32,
    iterations: u32,
    width: f32,
    height: f32,
    brightness: f32,
    pad: [f32; 3],
}

struct Config {
    monitor: Option<String>,
    load: u32,
    cpuWork: u32,
    seconds: f64,
    warmup: f64,
    buffers: u32,
    latency: u32,
    format: String,
    list: bool,
    fullscreen: bool,
    blt: bool,
    mode: Option<(u32, u32)>,
    profile: String,
    cap: f64,
    modeEveryMs: u32,
}

struct OutputInfo {
    adapter: IDXGIAdapter1,
    adapterName: String,
    vendorId: u32,
    adapterIndex: u32,
    outputIndex: u32,
    globalIndex: u32,
    deviceName: String,
    rect: RECT,
    primary: bool,
    hdr: bool,
    bitsPerColor: u32,
}

fn usage() -> ! {
    eprintln!("lance-bench [--monitor \\\\.\\DISPLAYn] [--profile gpu|cpu|capped] [--load N] [--cpu N] [--cap FPS] [--seconds S] [--warmup S] [--buffers 2|3] [--latency N] [--format auto|sdr|hdr10] [--mode-every MS] [--fullscreen] [--blt] [--mode WxH] [--list]");
    std::process::exit(2)
}

fn parseArgs() -> Config {
    let mut cfg = Config { monitor: None, load: 36, cpuWork: 100000, seconds: 20.0, warmup: 3.0, buffers: 2, latency: 3, format: "auto".to_string(), list: false, fullscreen: false, blt: false, mode: None, profile: "gpu".to_string(), cap: 0.0, modeEveryMs: 500 };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| usage());
        match arg.as_str() {
            "--profile" => {
                let name = value();
                let (load, cpu, cap) = match name.as_str() {
                    "gpu" => (36, 100000, 0.0),
                    "cpu" => (cpuProfileLoad, cpuProfileWork, 0.0),
                    "capped" => (cpuProfileLoad, cpuProfileWork, 240.0),
                    _ => usage(),
                };
                cfg.profile = name;
                cfg.load = load;
                cfg.cpuWork = cpu;
                cfg.cap = cap;
            }
            "--cap" => cfg.cap = value().parse().unwrap_or_else(|_| usage()),
            "--mode-every" => cfg.modeEveryMs = value().parse::<u32>().unwrap_or_else(|_| usage()).clamp(1, 5000),
            "--monitor" => cfg.monitor = Some(value()),
            "--load" => cfg.load = value().parse().unwrap_or_else(|_| usage()),
            "--cpu" => cfg.cpuWork = value().parse().unwrap_or_else(|_| usage()),
            "--seconds" => cfg.seconds = value().parse().unwrap_or_else(|_| usage()),
            "--warmup" => cfg.warmup = value().parse().unwrap_or_else(|_| usage()),
            "--buffers" => cfg.buffers = value().parse::<u32>().unwrap_or_else(|_| usage()).clamp(2, 3),
            "--latency" => cfg.latency = value().parse::<u32>().unwrap_or_else(|_| usage()).clamp(1, 16),
            "--format" => cfg.format = value(),
            "--list" => cfg.list = true,
            "--fullscreen" => cfg.fullscreen = true,
            "--blt" => cfg.blt = true,
            "--mode" => {
                let v = value();
                let (w, h) = v.split_once('x').unwrap_or_else(|| usage());
                cfg.mode = Some((w.parse().unwrap_or_else(|_| usage()), h.parse().unwrap_or_else(|_| usage())));
            }
            _ => usage(),
        }
    }
    cfg
}

fn wideToString(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn enumerateOutputs(factory: &IDXGIFactory6) -> Vec<OutputInfo> {
    let mut outputs = Vec::new();
    let mut globalIndex = 0;
    let mut adapterIndex = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(adapterIndex) } {
        let desc = unsafe { adapter.GetDesc1() }.unwrap_or_default();
        let adapterName = wideToString(&desc.Description);
        let mut outputIndex = 0;
        while let Ok(output) = unsafe { adapter.EnumOutputs(outputIndex) } {
            if let Ok(od) = unsafe { output.GetDesc() } {
                let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let primary = unsafe { GetMonitorInfoW(od.Monitor, &mut mi) }.as_bool() && (mi.dwFlags & MONITORINFOF_PRIMARY) != 0;
                let od1 = output.cast::<IDXGIOutput6>().ok().and_then(|o| unsafe { o.GetDesc1() }.ok()).unwrap_or_default();
                let hdr = od1.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
                outputs.push(OutputInfo { adapter: adapter.clone(), adapterName: adapterName.clone(), vendorId: desc.VendorId, adapterIndex, outputIndex, globalIndex, deviceName: wideToString(&od.DeviceName), rect: od.DesktopCoordinates, primary, hdr, bitsPerColor: od1.BitsPerColor });
            }
            outputIndex += 1;
            globalIndex += 1;
        }
        adapterIndex += 1;
    }
    outputs
}

fn monitorMatches(o: &OutputInfo, name: &str) -> bool {
    let wanted = name.trim_start_matches(['\\', '.', '/']);
    if let Ok(index) = wanted.parse::<u32>() {
        return o.globalIndex == index;
    }
    o.deviceName.trim_start_matches(['\\', '.']).eq_ignore_ascii_case(wanted)
}

fn findNvidiaAdapter(factory: &IDXGIFactory6) -> Option<IDXGIAdapter1> {
    let mut i = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE) } {
        if let Ok(desc) = unsafe { adapter.GetDesc1() } {
            if desc.VendorId == 0x10DE {
                return Some(adapter);
            }
        }
        i += 1;
    }
    None
}

fn compile(entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    let result = unsafe { D3DCompile(shaderSource.as_ptr().cast(), shaderSource.len(), s!("bench.hlsl"), None, None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut errors)) };
    if let Err(e) = result {
        let msg = errors.map(|b| unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())).into_owned() }).unwrap_or_default();
        bail!("shader compile failed: {e} {msg}");
    }
    let blob = code.ok_or_else(|| anyhow!("no shader blob"))?;
    Ok(unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) }.to_vec())
}

unsafe extern "system" fn wndProc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
            quitRequested.store(true, Ordering::Relaxed);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            unsafe { SetCursor(None) };
            LRESULT(1)
        }
        WM_CLOSE | WM_DESTROY => {
            quitRequested.store(true, Ordering::Relaxed);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn qpc() -> i64 {
    let mut v = 0;
    let _ = unsafe { QueryPerformanceCounter(&mut v) };
    v
}

fn forceForeground(hwnd: HWND) -> bool {
    unsafe {
        if GetForegroundWindow() == hwnd {
            return true;
        }
        let fg = GetForegroundWindow();
        let fgThread = GetWindowThreadProcessId(fg, None);
        let me = GetCurrentThreadId();
        let attached = fgThread != 0 && fgThread != me && AttachThreadInput(me, fgThread, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
        if attached {
            let _ = AttachThreadInput(me, fgThread, false);
        }
        GetForegroundWindow() == hwnd
    }
}

#[inline(never)]
fn cpuWork(iterations: u32, seed: u64) -> u64 {
    let mut x = seed | 1;
    let mut acc = 0.0f64;
    for _ in 0..iterations {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        acc = acc * 0.999 + (x & 0xffff) as f64 * 1.0e-3;
    }
    std::hint::black_box(x ^ acc.to_bits())
}

fn lowFps(sortedDesc: &[f32], fraction: f64) -> f64 {
    if sortedDesc.is_empty() {
        return 0.0;
    }
    let n = ((sortedDesc.len() as f64 * fraction).floor() as usize).max(1);
    let mean = sortedDesc[..n].iter().map(|&v| v as f64).sum::<f64>() / n as f64;
    if mean > 0.0 { 1000.0 / mean } else { 0.0 }
}

fn modeLetter(mode: usize) -> char {
    ['C', 'O', 'N', 'F', 'U', 'U'][mode.min(5)]
}

fn presentationMode(media: Option<&IDXGISwapChainMedia>) -> usize {
    let Some(media) = media else { return 5 };
    let mut stats = DXGI_FRAME_STATISTICS_MEDIA::default();
    if unsafe { media.GetFrameStatisticsMedia(&mut stats) }.is_err() {
        return 4;
    }
    (stats.CompositionMode.0 as usize).min(4)
}

struct Limiter {
    timer: HANDLE,
    periodTicks: i64,
    spinTicks: i64,
    freq: i64,
    next: i64,
}

impl Limiter {
    fn new(fps: f64, freq: i64) -> Result<Self> {
        let timer = unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) }.context("CreateWaitableTimerExW")?;
        Ok(Self { timer, periodTicks: (freq as f64 / fps).round() as i64, spinTicks: freq / 2000, freq, next: 0 })
    }

    fn wait(&mut self) {
        let now = qpc();
        if self.next == 0 || now - self.next > self.periodTicks {
            self.next = now;
        }
        let coarse = self.next - now - self.spinTicks;
        if coarse > 0 {
            let due = -(coarse as i128 * 10_000_000 / self.freq as i128) as i64;
            unsafe {
                if SetWaitableTimer(self.timer, &due, 0, None, None, false).is_ok() {
                    WaitForSingleObject(self.timer, INFINITE);
                }
            }
        }
        while qpc() < self.next {
            std::hint::spin_loop();
        }
        self.next += self.periodTicks;
    }
}

impl Drop for Limiter {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.timer) };
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn run(cfg: &Config) -> Result<serde_json::Value> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).context("CreateDXGIFactory2")?;
        let outputs = enumerateOutputs(&factory);
        if cfg.list {
            let list: Vec<_> = outputs.iter().map(|o| json!({ "globalIndex": o.globalIndex, "adapterIndex": o.adapterIndex, "outputIndex": o.outputIndex, "adapter": o.adapterName, "vendorId": o.vendorId, "deviceName": o.deviceName, "left": o.rect.left, "top": o.rect.top, "width": o.rect.right - o.rect.left, "height": o.rect.bottom - o.rect.top, "primary": o.primary, "hdr": o.hdr, "bitsPerColor": o.bitsPerColor })).collect();
            return Ok(serde_json::Value::Array(list));
        }
        let target = match &cfg.monitor {
            Some(name) => outputs.iter().find(|o| monitorMatches(o, name)).ok_or_else(|| anyhow!("monitor {name} not found"))?,
            None => outputs.iter().find(|o| o.primary).or(outputs.first()).ok_or_else(|| anyhow!("no outputs"))?,
        };
        let adapter = if target.vendorId == 0x10DE { target.adapter.clone() } else { findNvidiaAdapter(&factory).unwrap_or_else(|| target.adapter.clone()) };
        let adapterName = wideToString(&adapter.GetDesc1()?.Description);
        let (winWidth, winHeight) = ((target.rect.right - target.rect.left) as u32, (target.rect.bottom - target.rect.top) as u32);
        let (width, height) = cfg.mode.unwrap_or((winWidth, winHeight));

        let mut tearing = windows::core::BOOL(0);
        let factory5: IDXGIFactory5 = factory.cast()?;
        let tearingSupported = !cfg.fullscreen && factory5.CheckFeatureSupport(DXGI_FEATURE_PRESENT_ALLOW_TEARING, &mut tearing as *mut _ as *mut _, size_of::<windows::core::BOOL>() as u32).is_ok() && tearing.as_bool();

        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).context("D3D11CreateDevice")?;
        let device = device.ok_or_else(|| anyhow!("no device"))?;
        let context = context.ok_or_else(|| anyhow!("no context"))?;
        let dxgiDevice: IDXGIDevice1 = device.cast()?;
        dxgiDevice.SetMaximumFrameLatency(cfg.latency)?;

        let instance = GetModuleHandleW(None)?;
        let wc = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(wndProc), hInstance: instance.into(), lpszClassName: w!("LanceBenchWindow"), ..Default::default() };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(WS_EX_APPWINDOW, w!("LanceBenchWindow"), w!("lance-bench"), WS_POPUP, target.rect.left, target.rect.top, winWidth as i32, winHeight as i32, None, None, Some(instance.into()), None).context("CreateWindowExW")?;

        let hdrOut = match cfg.format.as_str() { "sdr" => false, "hdr10" => true, _ => target.hdr };
        let format = if hdrOut { DXGI_FORMAT_R10G10B10A2_UNORM } else { DXGI_FORMAT_B8G8R8A8_UNORM };
        let flags = if tearingSupported { DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32 } else { 0 } | if cfg.fullscreen { DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH.0 as u32 } else { 0 };
        let (swapEffect, bufferCount, scaling) = if cfg.blt { (DXGI_SWAP_EFFECT_DISCARD, 1, DXGI_SCALING_STRETCH) } else { (DXGI_SWAP_EFFECT_FLIP_DISCARD, cfg.buffers, DXGI_SCALING_NONE) };
        let scDesc = DXGI_SWAP_CHAIN_DESC1 { Width: width, Height: height, Format: format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: bufferCount, Scaling: scaling, SwapEffect: swapEffect, AlphaMode: DXGI_ALPHA_MODE_IGNORE, Flags: flags, ..Default::default() };
        let fsDesc = DXGI_SWAP_CHAIN_FULLSCREEN_DESC { RefreshRate: DXGI_RATIONAL { Numerator: 0, Denominator: 0 }, ScanlineOrdering: DXGI_MODE_SCANLINE_ORDER_UNSPECIFIED, Scaling: DXGI_MODE_SCALING_UNSPECIFIED, Windowed: true.into() };
        let swapChain = factory.CreateSwapChainForHwnd(&device, hwnd, &scDesc, if cfg.fullscreen { Some(&raw const fsDesc) } else { None }, None).context("CreateSwapChainForHwnd")?;
        if hdrOut {
            let sc3: IDXGISwapChain3 = swapChain.cast()?;
            let support = sc3.CheckColorSpaceSupport(DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020).unwrap_or(0);
            if support & DXGI_SWAP_CHAIN_COLOR_SPACE_SUPPORT_FLAG_PRESENT.0 as u32 != 0 {
                sc3.SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020)?;
            }
        }
        let _ = factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES);
        let mut fullscreenState = String::from("windowed");
        if cfg.fullscreen {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = forceForeground(hwnd);
            let mut output: Option<IDXGIOutput> = None;
            let mut index = 0;
            while let Ok(o) = adapter.EnumOutputs(index) {
                if o.GetDesc().is_ok_and(|d| wideToString(&d.DeviceName) == target.deviceName) {
                    output = Some(o);
                    break;
                }
                index += 1;
            }
            let mode = DXGI_MODE_DESC { Width: width, Height: height, Format: format, ..Default::default() };
            if let Err(e) = swapChain.ResizeTarget(&mode) {
                eprintln!("ResizeTarget failed: {e}");
            }
            fullscreenState = match swapChain.SetFullscreenState(true, output.as_ref()) {
                Ok(()) => {
                    swapChain.ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(flags as i32))?;
                    let mut isFull = windows::core::BOOL(0);
                    let _ = swapChain.GetFullscreenState(Some(&mut isFull), None);
                    format!("exclusive requested, GetFullscreenState {}", isFull.as_bool())
                }
                Err(e) => format!("SetFullscreenState failed: {e}"),
            };
            eprintln!("fullscreen: {fullscreenState}");
        }
        let backBuffer: ID3D11Texture2D = swapChain.GetBuffer(0)?;
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        device.CreateRenderTargetView(&backBuffer, None, Some(&mut rtv))?;
        drop(backBuffer);
        let rtvs = [rtv];

        let vsCode = compile(s!("vsMain"), s!("vs_5_0"))?;
        let psCode = compile(s!("psMain"), s!("ps_5_0"))?;
        let mut vs: Option<ID3D11VertexShader> = None;
        let mut ps: Option<ID3D11PixelShader> = None;
        device.CreateVertexShader(&vsCode, None, Some(&mut vs))?;
        device.CreatePixelShader(&psCode, None, Some(&mut ps))?;
        let bufDesc = D3D11_BUFFER_DESC { ByteWidth: size_of::<Params>() as u32, Usage: D3D11_USAGE_DYNAMIC, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, ..Default::default() };
        let mut cb: Option<ID3D11Buffer> = None;
        device.CreateBuffer(&bufDesc, None, Some(&mut cb))?;
        let cb = cb.ok_or_else(|| anyhow!("no constant buffer"))?;
        let cbs = [Some(cb.clone())];

        context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        context.VSSetShader(vs.as_ref(), None);
        context.PSSetShader(ps.as_ref(), None);
        context.PSSetConstantBuffers(0, Some(&cbs));
        context.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: width as f32, Height: height as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));

        SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
        if !cfg.fullscreen {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), target.rect.left, target.rect.top, width as i32, height as i32, SWP_SHOWWINDOW);
        }
        let foregroundAtStart = forceForeground(hwnd);
        ShowCursor(false);

        let mut freq = 0i64;
        let _ = QueryPerformanceFrequency(&mut freq);
        let freqF = freq as f64;
        let start = qpc();
        let warmupEnd = start + (cfg.warmup * freqF) as i64;
        let mut frameTimes: Vec<f32> = Vec::with_capacity((cfg.seconds * 3000.0) as usize + 4096);
        let mut measuring = false;
        let mut measureStart = 0i64;
        let mut measureEnd = 0i64;
        let mut last = 0i64;
        let mut nextFgCheck = start + freq / 2;
        let modeEvery = (freq * cfg.modeEveryMs as i64 / 1000).max(1);
        let mut nextModeCheck = start;
        let mut modeChanges: Vec<serde_json::Value> = Vec::new();
        let mut lastMode = usize::MAX;
        let mut modeSwitches = 0u32;
        let mut modeSamples = 0u32;
        let mut limiter = if cfg.cap > 0.0 { Some(Limiter::new(cfg.cap, freq)?) } else { None };
        let mut foregroundLost = 0u32;
        let mut foregroundChecks = 0u32;
        let mut msg = MSG::default();
        let mut seed = 0x9E3779B97F4A7C15u64;
        let mut presentError: Option<windows::core::HRESULT> = None;
        let mut params = Params { time: 0.0, iterations: cfg.load, width: width as f32, height: height as f32, brightness: if hdrOut { 0.55 } else { 1.0 }, pad: [0.0; 3] };
        let media: Option<IDXGISwapChainMedia> = swapChain.cast().ok();
        let mut modeCounts = [0u32; 6];
        let mut modeTrace = String::new();
        let mut presentErrors = 0u32;
        let mut occluded = 0u32;

        loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    quitRequested.store(true, Ordering::Relaxed);
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if quitRequested.load(Ordering::Relaxed) {
                break;
            }
            if let Some(limiter) = limiter.as_mut() {
                limiter.wait();
            }
            seed = cpuWork(cfg.cpuWork, seed);
            let now = qpc();
            params.time = ((now - start) as f64 / freqF) as f32;
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
                std::ptr::write(mapped.pData as *mut Params, params);
                context.Unmap(&cb, 0);
            }
            context.OMSetRenderTargets(Some(&rtvs), None);
            context.Draw(3, 0);
            let hr = swapChain.Present(0, if tearingSupported { DXGI_PRESENT_ALLOW_TEARING } else { DXGI_PRESENT(0) });
            if hr == DXGI_STATUS_OCCLUDED {
                occluded += 1;
            } else if hr.is_err() {
                presentErrors += 1;
                if !cfg.fullscreen || presentErrors > 100 {
                    presentError = Some(hr);
                    break;
                }
            }
            let now = qpc();
            if measuring {
                frameTimes.push(((now - last) as f64 * 1000.0 / freqF) as f32);
                last = now;
                if now >= measureEnd {
                    break;
                }
            } else if now >= warmupEnd {
                measuring = true;
                measureStart = now;
                measureEnd = now + (cfg.seconds * freqF) as i64;
                last = now;
            }
            if measuring && now >= nextModeCheck {
                nextModeCheck = now + modeEvery;
                modeSamples += 1;
                let mode = presentationMode(media.as_ref());
                modeCounts[mode] += 1;
                modeTrace.push(modeLetter(mode));
                if mode != lastMode {
                    if lastMode != usize::MAX {
                        modeSwitches += 1;
                    }
                    lastMode = mode;
                    if modeChanges.len() < 4000 {
                        modeChanges.push(json!([round2((now - measureStart) as f64 * 1000.0 / freqF), modeLetter(mode).to_string()]));
                    }
                }
            }
            if now >= nextFgCheck {
                nextFgCheck = now + freq / 2;
                if measuring {
                    foregroundChecks += 1;
                }
                if GetForegroundWindow() != hwnd {
                    if measuring {
                        foregroundLost += 1;
                    }
                    forceForeground(hwnd);
                }
            }
        }

        let completed = measuring && !quitRequested.load(Ordering::Relaxed);
        if cfg.fullscreen {
            let _ = swapChain.SetFullscreenState(false, None);
        }
        ShowCursor(true);
        SetThreadExecutionState(ES_CONTINUOUS);
        let _ = DestroyWindow(hwnd);
        if let Some(hr) = presentError {
            bail!("Present failed: {hr:?}");
        }

        let seconds = if measuring { (last - measureStart) as f64 / freqF } else { 0.0 };
        let frames = frameTimes.len();
        let avgFps = if seconds > 0.0 { frames as f64 / seconds } else { 0.0 };
        frameTimes.sort_unstable_by(|a, b| b.total_cmp(a));
        let p1 = lowFps(&frameTimes, 0.01);
        let p01 = lowFps(&frameTimes, 0.001);
        let worstMs = frameTimes.first().copied().unwrap_or(0.0) as f64;
        let at = |fraction: f64| frameTimes.get(((frames as f64 * fraction) as usize).min(frames.saturating_sub(1))).copied().unwrap_or(0.0) as f64;
        let medianMs = at(0.5);
        let p99Ms = at(0.01);
        let p999Ms = at(0.001);
        let over = |limit: f64| frameTimes.iter().take_while(|&&v| v as f64 > limit).count();
        let spikes2x = over(medianMs * 2.0);
        let spikes4x = over(medianMs * 4.0);
        let over8ms = over(1000.0 / 120.0);
        Ok(json!({ "avgFps": round2(avgFps), "p1LowFps": round2(p1), "p01LowFps": round2(p01), "frames": frames, "seconds": (seconds * 1000.0).round() / 1000.0, "worstFrameMs": round2(worstMs), "monitor": target.deviceName, "width": width, "height": height, "adapter": adapterName, "load": cfg.load, "cpuWork": cfg.cpuWork, "tearing": tearingSupported, "foregroundAtStart": foregroundAtStart, "foregroundLostChecks": foregroundLost, "foregroundChecks": foregroundChecks, "presentModeSamples": json!({ "composed": modeCounts[0], "overlay": modeCounts[1], "none": modeCounts[2], "compositionFailure": modeCounts[3], "unavailable": modeCounts[4] + modeCounts[5] }), "hdr": target.hdr, "swapFormat": if hdrOut { "hdr10" } else { "sdr" }, "completed": completed, "modeTrace": modeTrace, "fullscreen": fullscreenState, "occludedPresents": occluded, "presentErrors": presentErrors, "profile": cfg.profile, "cap": cfg.cap, "medianFrameMs": (medianMs * 1000.0).round() / 1000.0, "p99FrameMs": round2(p99Ms), "p999FrameMs": round2(p999Ms), "spikes2x": spikes2x, "spikes4x": spikes4x, "over8ms": over8ms, "modeEveryMs": cfg.modeEveryMs, "modeSamples": modeSamples, "modeSwitches": modeSwitches, "modeChanges": modeChanges }))
    }
}

fn main() {
    let cfg = parseArgs();
    match run(&cfg) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("lance-bench error: {e:#}");
            println!("{}", json!({ "error": format!("{e:#}") }));
            std::process::exit(1);
        }
    }
}
