use windows::Win32::Graphics::Dxgi::Common::{DXGI_MODE_ROTATION, DXGI_MODE_ROTATION_ROTATE90, DXGI_MODE_ROTATION_ROTATE180, DXGI_MODE_ROTATION_ROTATE270};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};

pub(crate) fn wideToString(wide: &[u16]) -> String {
    let len = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..len])
}

pub(crate) struct DpiScope(DPI_AWARENESS_CONTEXT);

impl DpiScope {
    pub(crate) fn perMonitor() -> Self {
        Self(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for DpiScope {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Rotation {
    #[default]
    Identity,
    Rotate90,
    Rotate180,
    Rotate270,
}

impl Rotation {
    pub(crate) fn fromDxgi(rotation: DXGI_MODE_ROTATION) -> Self {
        match rotation {
            DXGI_MODE_ROTATION_ROTATE90 => Self::Rotate90,
            DXGI_MODE_ROTATION_ROTATE180 => Self::Rotate180,
            DXGI_MODE_ROTATION_ROTATE270 => Self::Rotate270,
            _ => Self::Identity,
        }
    }

    pub(crate) fn swapsAxes(self) -> bool {
        matches!(self, Self::Rotate90 | Self::Rotate270)
    }

    pub(crate) fn apply(self, size: (u32, u32)) -> (u32, u32) {
        if self.swapsAxes() { (size.1, size.0) } else { size }
    }
}

pub(crate) fn evenFloor(value: u32) -> u32 {
    (value & !1).max(2)
}

pub(crate) fn outputSizeFor(sourceWidth: u32, sourceHeight: u32, outputHeight: u32) -> (u32, u32) {
    if outputHeight == 0 || outputHeight >= sourceHeight || sourceHeight == 0 {
        return (evenFloor(sourceWidth), evenFloor(sourceHeight));
    }
    let height = evenFloor(outputHeight);
    let width = ((sourceWidth as u64 * height as u64 + sourceHeight as u64 / 2) / sourceHeight as u64) as u32;
    (evenFloor(width), height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputSizes() {
        assert_eq!(outputSizeFor(2560, 1440, 0), (2560, 1440));
        assert_eq!(outputSizeFor(2560, 1440, 1080), (1920, 1080));
        assert_eq!(outputSizeFor(2560, 1440, 720), (1280, 720));
        assert_eq!(outputSizeFor(1920, 1080, 1440), (1920, 1080));
        assert_eq!(outputSizeFor(3440, 1440, 1080), (2580, 1080));
        assert_eq!(outputSizeFor(1366, 768, 0), (1366, 768));
        assert_eq!(outputSizeFor(1365, 767, 0), (1364, 766));
        assert_eq!(outputSizeFor(1920, 1200, 1081), (1728, 1080));
    }

    #[test]
    fn rotations() {
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED};
        assert_eq!(Rotation::fromDxgi(DXGI_MODE_ROTATION_UNSPECIFIED), Rotation::Identity);
        assert_eq!(Rotation::fromDxgi(DXGI_MODE_ROTATION_IDENTITY), Rotation::Identity);
        assert_eq!(Rotation::fromDxgi(DXGI_MODE_ROTATION_ROTATE90), Rotation::Rotate90);
        assert_eq!(Rotation::fromDxgi(DXGI_MODE_ROTATION_ROTATE180), Rotation::Rotate180);
        assert_eq!(Rotation::fromDxgi(DXGI_MODE_ROTATION_ROTATE270), Rotation::Rotate270);
        assert_eq!(Rotation::Rotate90.apply((2560, 1440)), (1440, 2560));
        assert_eq!(Rotation::Rotate270.apply((2560, 1440)), (1440, 2560));
        assert_eq!(Rotation::Rotate180.apply((2560, 1440)), (2560, 1440));
        assert_eq!(Rotation::Identity.apply((2560, 1440)), (2560, 1440));
    }
}
