use crate::util::fromWide;
use anyhow::Result;
use lance_ipc::MonitorInfo;
use std::collections::HashMap;
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetMonitorInfoW, MONITORINFO};
use windows::core::PCWSTR;

struct PathName {
    friendly: String,
    refreshHz: f64,
}

fn displayConfigNames() -> HashMap<String, PathName> {
    let mut map = HashMap::new();
    unsafe {
        let mut pathCount = 0u32;
        let mut modeCount = 0u32;
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut pathCount, &mut modeCount) != ERROR_SUCCESS {
            return map;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); pathCount as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); modeCount as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut pathCount, paths.as_mut_ptr(), &mut modeCount, modes.as_mut_ptr(), None) != ERROR_SUCCESS {
            return map;
        }
        paths.truncate(pathCount as usize);
        for p in &paths {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32, adapterId: p.sourceInfo.adapterId, id: p.sourceInfo.id };
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 {
                continue;
            }
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
            let friendly = if DisplayConfigGetDeviceInfo(&mut target.header) == 0 { fromWide(&target.monitorFriendlyDeviceName) } else { String::new() };
            let r = p.targetInfo.refreshRate;
            let refreshHz = if r.Denominator != 0 { r.Numerator as f64 / r.Denominator as f64 } else { 0.0 };
            map.insert(fromWide(&source.viewGdiDeviceName).to_ascii_uppercase(), PathName { friendly, refreshHz });
        }
    }
    map
}

pub fn listMonitors() -> Result<Vec<MonitorInfo>> {
    let names = displayConfigNames();
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
    let mut out = Vec::new();
    let mut a = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(a) } {
        a += 1;
        let adapterName = unsafe { adapter.GetDesc1() }.map(|d| fromWide(&d.Description)).unwrap_or_default();
        let mut o = 0u32;
        while let Ok(output) = unsafe { adapter.EnumOutputs(o) } {
            o += 1;
            let Ok(desc) = (unsafe { output.GetDesc() }) else { continue };
            if !desc.AttachedToDesktop.as_bool() {
                continue;
            }
            let id = fromWide(&desc.DeviceName);
            let r = desc.DesktopCoordinates;
            let mut width = (r.right - r.left).max(0) as u32;
            let mut height = (r.bottom - r.top).max(0) as u32;
            let mut refreshHz = 0.0;
            let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
            let wideId: Vec<u16> = desc.DeviceName.to_vec();
            if unsafe { EnumDisplaySettingsW(PCWSTR(wideId.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool() {
                if mode.dmPelsWidth > 0 && mode.dmPelsHeight > 0 {
                    width = mode.dmPelsWidth;
                    height = mode.dmPelsHeight;
                }
                refreshHz = mode.dmDisplayFrequency as f64;
            }
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let primary = unsafe { GetMonitorInfoW(desc.Monitor, &mut info) }.as_bool() && info.dwFlags & 1 != 0;
            let extra = names.get(&id.to_ascii_uppercase());
            if let Some(n) = extra {
                if n.refreshHz > 1.0 {
                    refreshHz = (n.refreshHz * 1000.0).round() / 1000.0;
                }
            }
            let friendly = extra.map(|n| n.friendly.clone()).filter(|f| !f.is_empty()).unwrap_or_else(|| id.trim_start_matches("\\\\.\\").to_string());
            out.push(MonitorInfo { id, name: friendly, adapter: adapterName.clone(), width, height, refreshHz, x: r.left, y: r.top, primary });
        }
    }
    out.sort_by(|a, b| b.primary.cmp(&a.primary).then(a.x.cmp(&b.x)).then(a.y.cmp(&b.y)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn listsRealMonitors() {
        let list = super::listMonitors().unwrap();
        for m in &list {
            eprintln!("{} | {} | {} | {}x{} @ {} Hz | ({}, {}) primary={}", m.id, m.name, m.adapter, m.width, m.height, m.refreshHz, m.x, m.y, m.primary);
        }
        assert!(!list.is_empty());
        assert_eq!(list.iter().filter(|m| m.primary).count(), 1);
        assert!(list[0].primary);
        assert!(list.iter().all(|m| m.id.starts_with("\\\\.\\DISPLAY") && m.width > 0 && m.refreshHz > 0.0));
    }
}
