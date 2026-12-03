use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use lance_ipc::MonitorInfo;
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS,
    QueryDisplayConfig,
};
use windows::Win32::Foundation::{ERROR_SUCCESS, LUID};
use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_OUTPUT_DESC, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput, IDXGIOutput1, IDXGIOutput6,
};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::core::Interface;

use crate::util::{DpiScope, wideToString};

const monitorInfoPrimary: u32 = 1;
const advancedColorEnabled: u32 = 2;
const wideColorEnforced: u32 = 4;
const colorCheckHns: i64 = 10_000_000;

pub(crate) struct OutputEntry {
    pub adapter: IDXGIAdapter1,
    pub output: IDXGIOutput,
    pub desc: DXGI_OUTPUT_DESC,
    pub adapterDesc: DXGI_ADAPTER_DESC1,
    pub deviceName: String,
    pub primary: bool,
}

impl OutputEntry {
    pub fn size(&self) -> (u32, u32) {
        let r = self.desc.DesktopCoordinates;
        ((r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32)
    }

    pub fn adapterLuid(&self) -> LUID {
        self.adapterDesc.AdapterLuid
    }
}

pub(crate) fn outputIsHdr(entry: &OutputEntry) -> bool {
    entry.output.cast::<IDXGIOutput6>().ok().and_then(|o| unsafe { o.GetDesc1() }.ok()).is_some_and(|d| d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020)
}

fn isPrimary(monitor: HMONITOR) -> bool {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(monitor, &mut info).as_bool() && info.dwFlags & monitorInfoPrimary != 0 }
}

pub(crate) fn enumerateOutputs() -> Result<Vec<OutputEntry>> {
    let _dpi = DpiScope::perMonitor();
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.context("CreateDXGIFactory1")?;
    let mut entries: Vec<OutputEntry> = Vec::new();
    let mut adapterIndex = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(adapterIndex) } {
        adapterIndex += 1;
        let Ok(adapterDesc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if adapterDesc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let mut outputIndex = 0;
        while let Ok(output) = unsafe { adapter.EnumOutputs(outputIndex) } {
            outputIndex += 1;
            let Ok(desc) = (unsafe { output.GetDesc() }) else { continue };
            if !desc.AttachedToDesktop.as_bool() || output.cast::<IDXGIOutput1>().is_err() {
                continue;
            }
            let r = desc.DesktopCoordinates;
            if r.right <= r.left || r.bottom <= r.top {
                continue;
            }
            let deviceName = wideToString(&desc.DeviceName);
            if entries.iter().any(|e| e.deviceName.eq_ignore_ascii_case(&deviceName)) {
                continue;
            }
            let primary = isPrimary(desc.Monitor);
            entries.push(OutputEntry { adapter: adapter.clone(), output, desc, adapterDesc, deviceName, primary });
        }
    }
    Ok(entries)
}

pub(crate) fn findOutput(monitorId: &str) -> Result<OutputEntry> {
    let entries = enumerateOutputs()?;
    if entries.is_empty() {
        bail!("no desktop outputs available for capture");
    }
    let wanted = monitorId.trim();
    let names: Vec<String> = entries.iter().map(|e| e.deviceName.clone()).collect();
    let found = if wanted.is_empty() {
        let index = entries.iter().position(|e| e.primary).unwrap_or(0);
        entries.into_iter().nth(index)
    } else {
        entries.into_iter().find(|e| e.deviceName.eq_ignore_ascii_case(wanted))
    };
    found.with_context(|| format!("monitor {wanted:?} not found (available: {})", names.join(", ")))
}

struct DisplayName {
    friendly: String,
    refreshHz: f64,
}

fn activePaths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
    let mut pathCount = 0u32;
    let mut modeCount = 0u32;
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut pathCount, &mut modeCount) != ERROR_SUCCESS {
            return Vec::new();
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); pathCount as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); modeCount as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut pathCount, paths.as_mut_ptr(), &mut modeCount, modes.as_mut_ptr(), None) != ERROR_SUCCESS {
            return Vec::new();
        }
        paths.truncate(pathCount as usize);
        paths
    }
}

fn sourceGdiName(path: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
    let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
    source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
    source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
    source.header.adapterId = path.sourceInfo.adapterId;
    source.header.id = path.sourceInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 {
        return None;
    }
    Some(wideToString(&source.viewGdiDeviceName))
}

fn displayConfigNames() -> HashMap<String, DisplayName> {
    let mut map = HashMap::new();
    for path in &activePaths() {
        let Some(gdiName) = sourceGdiName(path) else { continue };
        let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
        target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
        target.header.adapterId = path.targetInfo.adapterId;
        target.header.id = path.targetInfo.id;
        let friendly = if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } == 0 { wideToString(&target.monitorFriendlyDeviceName) } else { String::new() };
        let rate = path.targetInfo.refreshRate;
        let refreshHz = if rate.Denominator != 0 { rate.Numerator as f64 / rate.Denominator as f64 } else { 0.0 };
        map.entry(gdiName.to_ascii_uppercase()).or_insert(DisplayName { friendly, refreshHz: (refreshHz * 1000.0).round() / 1000.0 });
    }
    map
}

fn whiteScaleOf(path: &DISPLAYCONFIG_PATH_INFO) -> Option<f32> {
    let mut level = DISPLAYCONFIG_SDR_WHITE_LEVEL::default();
    level.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL;
    level.header.size = size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32;
    level.header.adapterId = path.targetInfo.adapterId;
    level.header.id = path.targetInfo.id;
    (unsafe { DisplayConfigGetDeviceInfo(&mut level.header) } == 0 && level.SDRWhiteLevel > 0).then(|| 1000.0 / level.SDRWhiteLevel as f32)
}

fn hdrEnabledOf(path: &DISPLAYCONFIG_PATH_INFO) -> Option<bool> {
    let mut info = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
    info.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
    info.header.size = size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32;
    info.header.adapterId = path.targetInfo.adapterId;
    info.header.id = path.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut info.header) } != 0 {
        return None;
    }
    let bits = unsafe { info.Anonymous.value };
    Some(bits & advancedColorEnabled != 0 && bits & wideColorEnforced == 0)
}

fn pathFor(paths: &[DISPLAYCONFIG_PATH_INFO], deviceName: &str) -> Option<DISPLAYCONFIG_PATH_INFO> {
    paths.iter().find(|p| sourceGdiName(p).is_some_and(|n| n.eq_ignore_ascii_case(deviceName))).copied()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DisplayColor {
    pub hdr: Option<bool>,
    pub whiteScale: f32,
}

pub(crate) fn displayColor(deviceName: &str) -> DisplayColor {
    match pathFor(&activePaths(), deviceName) {
        Some(path) => DisplayColor { hdr: hdrEnabledOf(&path), whiteScale: whiteScaleOf(&path).unwrap_or(1.0) },
        None => DisplayColor { hdr: None, whiteScale: 1.0 },
    }
}

pub(crate) struct ColorWatch {
    deviceName: String,
    last: DisplayColor,
    checkedHns: i64,
}

impl ColorWatch {
    pub fn new(deviceName: &str, nowHns: i64) -> Self {
        Self { deviceName: deviceName.to_string(), last: displayColor(deviceName), checkedHns: nowHns }
    }

    pub fn current(&self) -> DisplayColor {
        self.last
    }

    pub fn refresh(&mut self, nowHns: i64) -> DisplayColor {
        self.checkedHns = nowHns;
        self.last = displayColor(&self.deviceName);
        self.last
    }

    pub fn poll(&mut self, nowHns: i64) -> Option<DisplayColor> {
        if nowHns - self.checkedHns < colorCheckHns {
            return None;
        }
        let before = self.last;
        let color = self.refresh(nowHns);
        (color != before).then_some(color)
    }
}

fn displayNumber(id: &str) -> u32 {
    id.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(u32::MAX)
}

pub fn listMonitors() -> Result<Vec<MonitorInfo>> {
    let _dpi = DpiScope::perMonitor();
    let names = displayConfigNames();
    let entries = enumerateOutputs()?;
    let mut list = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        let (width, height) = entry.size();
        let r = entry.desc.DesktopCoordinates;
        let known = names.get(&entry.deviceName.to_ascii_uppercase());
        let friendly = known.map(|n| n.friendly.trim().to_string()).filter(|n| !n.is_empty());
        let name = friendly.unwrap_or_else(|| format!("Monitor {}", index + 1));
        let refreshHz = known.map(|n| n.refreshHz).unwrap_or(0.0);
        let adapter = wideToString(&entry.adapterDesc.Description).trim().to_string();
        list.push(MonitorInfo { id: entry.deviceName.clone(), name, adapter, width, height, refreshHz, x: r.left, y: r.top, primary: entry.primary });
    }
    list.sort_by_key(|m| (!m.primary, displayNumber(&m.id)));
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorWatchPollsOncePerInterval() {
        let entry = findOutput("").unwrap();
        let mut watch = ColorWatch::new(&entry.deviceName, 0);
        assert!(watch.current().whiteScale > 0.0);
        assert_eq!(watch.poll(colorCheckHns - 1), None);
        let started = std::time::Instant::now();
        assert_eq!(watch.poll(colorCheckHns), None);
        let cost = started.elapsed();
        println!("{}: {:?}, poll cost {cost:?}", entry.deviceName, watch.current());
        assert_eq!(watch.current().hdr, Some(outputIsHdr(&entry)));
    }
}
