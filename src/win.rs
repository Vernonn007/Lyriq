//! Small favours from Windows.

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::{DataExchange::*, Memory::*};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::{Shell::*, WindowsAndMessaging::*};

pub fn copy(t: &str) {
    if t.is_empty() {
        return;
    }
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let u: Vec<u16> = t.encode_utf16().chain([0]).collect();
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2) {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len());
                let _ = GlobalUnlock(h);
                let _ = SetClipboardData(13, Some(HANDLE(h.0)));
            }
        }
        let _ = CloseClipboard();
    }
}
pub fn paste() -> String {
    unsafe {
        if OpenClipboard(None).is_err() {
            return String::new();
        }
        let mut s = String::new();
        if let Ok(h) = GetClipboardData(13) {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if !p.is_null() {
                s = PCWSTR(p).to_string().unwrap_or_default();
                let _ = GlobalUnlock(g);
            }
        }
        let _ = CloseClipboard();
        s
    }
}
/// Windows' own colour picker; `c` is 0xRRGGBB.
pub fn colour(owner: HWND, c: u32) -> Option<u32> {
    unsafe {
        let flip = |c: u32| (c & 0xFF) << 16 | c & 0xFF00 | c >> 16;
        let mut own = [COLORREF(0xFFFFFF); 16];
        let mut d = CHOOSECOLORW {
            lStructSize: size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: owner,
            rgbResult: COLORREF(flip(c)),
            lpCustColors: own.as_mut_ptr(),
            Flags: CC_FULLOPEN | CC_RGBINIT,
            ..Default::default()
        };
        ChooseColorW(&mut d).as_bool().then(|| flip(d.rgbResult.0))
    }
}
pub fn choose_video(owner: HWND) -> Option<String> {
    unsafe {
        let mut b = [0u16; 1024];
        let f: Vec<u16> = "Video files\0*.mp4;*.mov;*.m4v;*.webm\0All files\0*.*\0\0".encode_utf16().collect();
        let mut d = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: PCWSTR(f.as_ptr()),
            lpstrFile: PWSTR(b.as_mut_ptr()),
            nMaxFile: 1024,
            lpstrTitle: w!("Choose an animated cover video"),
            Flags: OFN_FILEMUSTEXIST | OFN_EXPLORER | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        GetOpenFileNameW(&mut d).as_bool().then(|| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))
    }
}
pub fn browse(url: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
    }
}

pub struct Screen {
    pub name: String,
    pub r: RECT,
    pub work: RECT,
    pub main: bool,
}
pub fn screens() -> Vec<Screen> {
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool() {
            let n = i.szDevice.iter().position(|c| *c == 0).unwrap_or(32);
            (*(l.0 as *mut Vec<Screen>)).push(Screen {
                name: String::from_utf16_lossy(&i.szDevice[..n]),
                r: i.monitorInfo.rcMonitor,
                work: i.monitorInfo.rcWork,
                main: i.monitorInfo.dwFlags & 1 != 0,
            });
        }
        true.into()
    }
    let mut v: Vec<Screen> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(one), LPARAM(&mut v as *mut _ as isize));
    }
    // for trying out two monitors on one: each half of it counts as a monitor
    if std::env::var_os("LYRIQ_HALVES").is_some() && v.len() == 1 {
        let mid = (v[0].r.left + v[0].r.right) / 2;
        let (r, w) = (v[0].r, v[0].work);
        v.push(Screen { name: format!("{}-B", v[0].name), r: RECT { left: mid, ..r }, work: RECT { left: mid, ..w }, main: false });
        v[0].r.right = mid;
        v[0].work.right = mid;
    }
    v
}
/// Tells Windows which graphics card an app should get; true if that changed something.
pub fn prefer_gpu(exe: &str, want: &str) -> bool {
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut k = HKEY::default();
        if RegCreateKeyW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\DirectX\\UserGpuPreferences"), &mut k).is_err() {
            return false;
        }
        let name = HSTRING::from(exe);
        let mut b = [0u16; 64];
        let mut n = 128u32;
        let had = RegQueryValueExW(k, &name, None, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok()
            && String::from_utf16_lossy(&b[..n as usize / 2]).trim_end_matches('\0') == want;
        let mut changed = false;
        if !had {
            let v: Vec<u8> = want.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect();
            changed = RegSetValueExW(k, &name, None, REG_SZ, Some(&v)).is_ok();
        }
        let _ = RegCloseKey(k);
        changed
    }
}
/// Asks Windows not to slow the app down to save power, or lets it.
pub fn full_speed(on: bool) {
    use windows::Win32::System::Threading::*;
    static WAS: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(-1);
    if WAS.swap(on as i8, std::sync::atomic::Ordering::Relaxed) == on as i8 {
        return;
    }
    unsafe {
        let s = [1u32, if on { 5 } else { 0 }, 0];
        let p = GetCurrentProcess();
        let _ = SetProcessInformation(p, ProcessPowerThrottling, s.as_ptr() as _, 12);
        let _ = SetPriorityClass(p, if on { ABOVE_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS });
    }
}
