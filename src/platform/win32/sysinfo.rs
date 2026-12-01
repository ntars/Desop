//! 系统监控数据采集（T-M3-04 状态项 + T-M3-13 监控小组件）。
//!
//! 全部为只读查询，无网络、无第三方依赖（R-DES-14 小组件不联网）。

use std::sync::Mutex;
use std::time::Instant;

use anyhow::{bail, Result};
use windows::core::PCWSTR;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

pub use crate::platform::{LocalClock, SysSnapshot};

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

/// 上一次 GetSystemTimes 的采样，用于算增量。
static LAST_CPU: Mutex<Option<(u64, u64, Instant)>> = Mutex::new(None);

fn cpu_percent() -> f32 {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: 三个出参都是栈上变量。
    if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
        return 0.0;
    }
    let idle = ft_to_u64(idle);
    // Kernel 时间包含 idle，busy = kernel + user - idle。
    let busy = ft_to_u64(kernel) + ft_to_u64(user) - idle;

    let mut guard = match LAST_CPU.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let pct = match *guard {
        Some((last_busy, last_idle, _)) => {
            let d_busy = busy.saturating_sub(last_busy) as f32;
            let d_idle = idle.saturating_sub(last_idle) as f32;
            let total = d_busy + d_idle;
            if total <= 0.0 {
                0.0
            } else {
                (d_busy / total * 100.0).clamp(0.0, 100.0)
            }
        }
        None => 0.0,
    };
    *guard = Some((busy, idle, Instant::now()));
    pct
}

fn memory() -> (f32, u64, u64) {
    let mut s = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: dwLength 已按结构体大小填好。
    if unsafe { GlobalMemoryStatusEx(&mut s) }.is_err() {
        return (0.0, 0, 0);
    }
    const MB: u64 = 1024 * 1024;
    (
        s.dwMemoryLoad as f32,
        s.ullTotalPhys.saturating_sub(s.ullAvailPhys) / MB,
        s.ullTotalPhys / MB,
    )
}

fn disk() -> (f32, f32, f32) {
    let mut free = 0u64;
    let mut total = 0u64;
    let mut avail = 0u64;
    let root: Vec<u16> = "C:\\\0".encode_utf16().collect();
    // SAFETY: PCWSTR 指向以 NUL 结尾的宽字符缓冲。
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(root.as_ptr()),
            Some(&mut avail),
            Some(&mut total),
            Some(&mut free),
        )
    };
    if ok.is_err() || total == 0 {
        return (0.0, 0.0, 0.0);
    }
    const GB: f32 = 1024.0 * 1024.0 * 1024.0;
    let used = total.saturating_sub(avail);
    (
        used as f32 / total as f32 * 100.0,
        avail as f32 / GB,
        total as f32 / GB,
    )
}

fn battery() -> (Option<i32>, bool) {
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: 唯一出参是栈上结构体。
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
        return (None, false);
    }
    // BatteryFlag 128 = 无系统电池。
    if s.BatteryFlag == 128 {
        return (None, false);
    }
    let pct = if s.BatteryLifePercent == 255 {
        -1
    } else {
        s.BatteryLifePercent as i32
    };
    (Some(pct), s.ACLineStatus == 1)
}

fn volume() -> (u8, bool) {
    // SAFETY: 只查询当前进程的默认波形输出音量；返回 MMRESULT，0 = MMSYSERR_NOERROR。
    let mut v = 0u32;
    if unsafe { windows::Win32::Media::Audio::waveOutGetVolume(None, &mut v) } != 0 {
        return (100, false);
    }
    // 高低 16 位分别是左右声道，取平均后换算百分比。
    let left = (v & 0xFFFF) as f32;
    let right = ((v >> 16) & 0xFFFF) as f32;
    let pct = ((left + right) / 2.0 / 65535.0 * 100.0).round() as u8;
    (pct.min(100), pct == 0)
}

fn online() -> bool {
    // SAFETY: 只写栈上 flag；返回 Err 表示无连接。
    unsafe {
        let mut flags = windows::Win32::Networking::WinInet::INTERNET_CONNECTION::default();
        windows::Win32::Networking::WinInet::InternetGetConnectedState(&mut flags, None).is_ok()
    }
}

/// 蓝牙：查 `bthserv` 服务是否在跑（权威来源，用户关蓝牙时服务会停）。
fn bluetooth_on() -> bool {
    use windows::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT,
        SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS,
    };
    // SAFETY: 句柄成对释放；查询失败一律当「关」。
    unsafe {
        let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else {
            return false;
        };
        let name = windows::core::HSTRING::from("bthserv");
        let svc = OpenServiceW(scm, &name, SERVICE_QUERY_STATUS);
        let out = match svc {
            Ok(h) => {
                let mut st = SERVICE_STATUS::default();
                let ok = QueryServiceStatus(h, &mut st).is_ok();
                let _ = CloseServiceHandle(h);
                ok && st.dwCurrentState == SERVICE_RUNNING
            }
            Err(_) => false,
        };
        let _ = CloseServiceHandle(scm);
        out
    }
}

/// 勿扰（专注助手）：`NOC_GLOBAL_SETTING_TOASTS_ENABLED = 0` 即通知被关掉。
/// 读不到（老系统 / 键不存在）按「关」处理——状态项显示 `—` 会更让人困惑。
fn dnd_on() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, KEY_QUERY_VALUE, REG_DWORD,
    };
    let path: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\0"
        .encode_utf16()
        .collect();
    let value: Vec<u16> = "NOC_GLOBAL_SETTING_TOASTS_ENABLED\0"
        .encode_utf16()
        .collect();
    // SAFETY: 所有指针指向本函数栈上的缓冲区；键句柄成对关闭。
    unsafe {
        let mut key = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            KEY_QUERY_VALUE,
            &mut key,
        )
        .is_err()
        {
            return false;
        }
        let mut kind = REG_DWORD;
        let mut data: u32 = 1;
        let mut size = std::mem::size_of::<u32>() as u32;
        let rc = RegQueryValueExW(
            key,
            PCWSTR(value.as_ptr()),
            None,
            Some(&mut kind),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        rc.is_ok() && data == 0
    }
}

fn input_method() -> String {
    // SAFETY: 纯查询；GetForegroundWindow 可能为空，此时用线程布局。
    unsafe {
        let hwnd = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
        let tid = if hwnd.0.is_null() {
            windows::Win32::System::Threading::GetCurrentThreadId()
        } else {
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, None)
        };
        let hkl = windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout(tid);
        // HKL 低 16 位即 LANGID；SORT_DEFAULT 为 0，因此 LANGID 可直接当 LCID 用。
        let lang_id = (hkl.0 as u32) & 0xFFFF;
        let mut buf = [0u16; 128];
        let n = windows::Win32::Globalization::GetLocaleInfoW(
            lang_id,
            windows::Win32::Globalization::LOCALE_SLOCALIZEDDISPLAYNAME,
            Some(&mut buf),
        );
        if n > 0 {
            String::from_utf16_lossy(&buf[..(n as usize - 1).min(buf.len())])
        } else {
            format!("0x{lang_id:04X}")
        }
    }
}

pub fn snapshot() -> Result<SysSnapshot> {
    let (mem_percent, mem_used_mb, mem_total_mb) = memory();
    let (disk_percent, disk_free_gb, disk_total_gb) = disk();
    let (battery_percent, battery_charging) = battery();
    let (volume_percent, volume_muted) = volume();
    Ok(SysSnapshot {
        cpu_percent: cpu_percent(),
        mem_percent,
        mem_used_mb,
        mem_total_mb,
        disk_percent,
        disk_free_gb,
        disk_total_gb,
        battery_percent,
        battery_charging,
        volume_percent,
        volume_muted,
        online: online(),
        bluetooth_on: bluetooth_on(),
        dnd_on: dnd_on(),
        input_method: input_method(),
    })
}

/// 本地时间（T-M3-04）。用 `GetLocalTime` 而不是自己算时区，
/// 夏令时/时区变更交给系统。
pub fn now() -> LocalClock {
    // SAFETY: 无参数、无指针。
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    LocalClock {
        year: st.wYear,
        month: st.wMonth as u8,
        day: st.wDay as u8,
        weekday: st.wDayOfWeek as u8,
        hour: st.wHour as u8,
        minute: st.wMinute as u8,
        second: st.wSecond as u8,
    }
}

/// CPU 首次采样没有基准，调用方应在启动时预热一次。
pub fn warm_up() -> Result<()> {
    std::thread::sleep(std::time::Duration::from_millis(120));
    let s = cpu_percent();
    if s.is_nan() {
        bail!("CPU 采样异常");
    }
    Ok(())
}
