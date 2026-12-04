//! What the player's PC offers the graphics settings: the primary monitor's mode and the
//! graphics card. Read from Windows (display settings and DXGI); `None` where it can't be read.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    /// The desktop resolution, in physical pixels.
    pub width: u32,
    pub height: u32,
    /// The refresh rate Windows runs the monitor at, in Hz. Windows rounds down: 59 for 59.94,
    /// 119 for 119.88, as Community Shaders reads it too.
    pub refresh_rate: u32,
    /// The highest refresh rate the monitor offers at this resolution.
    pub max_refresh_rate: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    pub vendor: GpuVendor,
    /// Dedicated video memory, in MB.
    pub vram_mb: u64,
    /// An NVIDIA RTX card, so DLSS works.
    pub dlss: bool,
}

impl Gpu {
    /// A card from its DXGI description: name, PCI vendor id and dedicated memory.
    pub fn from_adapter(name: &str, vendor_id: u32, vram_mb: u64) -> Gpu {
        let vendor = match vendor_id {
            0x10DE => GpuVendor::Nvidia,
            0x1002 | 0x1022 => GpuVendor::Amd,
            0x8086 => GpuVendor::Intel,
            _ => GpuVendor::Other,
        };
        // Every GeForce, Quadro and workstation RTX card has the tensor cores DLSS needs; GTX cards don't.
        let dlss = vendor == GpuVendor::Nvidia && name.to_ascii_uppercase().contains("RTX");
        Gpu { name: name.trim().to_string(), vendor, vram_mb, dlss }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub monitor: Option<Monitor>,
    /// The card with the most dedicated memory: the one games run on.
    pub gpu: Option<Gpu>,
}

pub fn detect() -> Hardware {
    Hardware { monitor: primary_monitor(), gpu: gpu() }
}

/// The graphics card, read once per run: it doesn't change while Sovngarde runs.
pub fn gpu_cached() -> Option<&'static Gpu> {
    static GPU: std::sync::OnceLock<Option<Gpu>> = std::sync::OnceLock::new();
    GPU.get_or_init(gpu).as_ref()
}

#[cfg(windows)]
pub fn primary_monitor() -> Option<Monitor> {
    use windows_sys::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};

    let read = |index: u32| -> Option<DEVMODEW> {
        // SAFETY: DEVMODEW is plain data; dmSize tells Windows which version of it we pass.
        let mut mode: DEVMODEW = unsafe { std::mem::zeroed() };
        mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        // A null device name means the primary display.
        let ok = unsafe { EnumDisplaySettingsW(std::ptr::null(), index, &mut mode) };
        (ok != 0).then_some(mode)
    };
    let current = read(ENUM_CURRENT_SETTINGS)?;
    let (width, height) = (current.dmPelsWidth, current.dmPelsHeight);
    if width == 0 || height == 0 {
        return None;
    }
    // 0 and 1 mean "the hardware's default rate".
    let refresh_rate = if current.dmDisplayFrequency > 1 { current.dmDisplayFrequency } else { 60 };
    let mut max_refresh_rate = refresh_rate;
    for index in 0..4096 {
        let Some(mode) = read(index) else { break };
        if mode.dmPelsWidth == width && mode.dmPelsHeight == height {
            max_refresh_rate = max_refresh_rate.max(mode.dmDisplayFrequency);
        }
    }
    Some(Monitor { width, height, refresh_rate, max_refresh_rate })
}

#[cfg(not(windows))]
pub fn primary_monitor() -> Option<Monitor> {
    None
}

/// Windows' name for the stand-in display it shows when no screen is on: the monitor is off or unplugged, or
/// the session is remote with the console's screen dark.
const NO_SCREEN: &str = "WinDisc";

/// True when a real screen shows the desktop. Without one the game still runs, but a screenshot or a save
/// waits for a frame that never comes, and the game freezes (seen on 2026-12-03).
#[cfg(windows)]
pub fn screen_attached() -> bool {
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };

    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> windows_sys::core::BOOL {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: `info` is a MONITORINFOEXW, and cbSize says so; `data` is the `&mut Vec` passed below.
        let names = unsafe { &mut *(data as *mut Vec<String>) };
        if unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()) } != 0 {
            let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
            names.push(String::from_utf16_lossy(&info.szDevice[..len]));
        }
        1
    }

    let mut names: Vec<String> = Vec::new();
    // SAFETY: the callback only runs during this call, while `names` is alive.
    let ok =
        unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), (&raw mut names) as LPARAM) };
    // If Windows can't say, assume a screen: the test then runs in full.
    ok == 0 || is_real_screen(&names)
}

#[cfg(not(windows))]
pub fn screen_attached() -> bool {
    true
}

fn is_real_screen<S: AsRef<str>>(devices: &[S]) -> bool {
    devices.iter().any(|d| !d.as_ref().eq_ignore_ascii_case(NO_SCREEN))
}

#[cfg(windows)]
pub fn gpu() -> Option<Gpu> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};

    // SAFETY: plain COM calls; the interfaces release themselves when dropped.
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let mut best: Option<Gpu> = None;
    for index in 0..16 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else { break };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..len]);
        let card = Gpu::from_adapter(&name, desc.VendorId, desc.DedicatedVideoMemory as u64 / (1024 * 1024));
        if best.as_ref().is_none_or(|b| card.vram_mb > b.vram_mb) {
            best = Some(card);
        }
    }
    best
}

#[cfg(not(windows))]
pub fn gpu() -> Option<Gpu> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_stand_in_display_is_no_screen() {
        assert!(is_real_screen(&["\\\\.\\DISPLAY1"]));
        assert!(is_real_screen(&["WinDisc", "\\\\.\\DISPLAY2"]));
        assert!(!is_real_screen(&["WinDisc"]));
        assert!(!is_real_screen::<&str>(&[]));
    }

    #[test]
    fn dlss_needs_an_nvidia_rtx_card() {
        assert!(Gpu::from_adapter("NVIDIA GeForce RTX 4080", 0x10DE, 16376).dlss);
        assert!(Gpu::from_adapter("NVIDIA RTX A4000", 0x10DE, 16376).dlss);
        assert!(!Gpu::from_adapter("NVIDIA GeForce GTX 1660 SUPER", 0x10DE, 6144).dlss);
        let amd = Gpu::from_adapter("AMD Radeon RX 7900 XTX ", 0x1002, 24560);
        assert!(!amd.dlss && amd.vendor == GpuVendor::Amd && amd.name == "AMD Radeon RX 7900 XTX");
        assert_eq!(Gpu::from_adapter("Intel(R) Arc(TM) A770", 0x8086, 16000).vendor, GpuVendor::Intel);
    }

    #[test]
    fn this_machine_reports_sane_values() {
        // Only checks what Windows reports when it reports something (CI has no monitor).
        if let Some(m) = primary_monitor() {
            assert!(m.width >= 320 && m.height >= 200 && m.refresh_rate >= 24);
            assert!(m.max_refresh_rate >= m.refresh_rate);
        }
        if let Some(g) = gpu() {
            assert!(!g.name.is_empty());
        }
    }
}
