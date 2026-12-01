//! 音量与屏幕亮度采集（T-M4-04 灵动岛系统事件项）。
//!
//! 音量走 Core Audio 的 `IAudioEndpointVolume`（默认渲染端点），亮度走 Dxva2 的
//! `GetMonitorBrightness`（仅物理显示器支持，台机 / 外接屏经常返回不支持）。
//!
//! 二者都只读不写：T-M4-04 只要求「变化时显示一条事件」，不要求从岛上调音量。

use windows::core::Interface;
use windows::Win32::Devices::Display::{
    GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
    PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};

/// COM 只初始化一次；`RPC_E_CHANGED_MODE` 说明别的线程已按别的套间模型初始化，
/// 这种情况继续用即可（Core Audio 两种套间模型都能用）。
struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn new() -> Self {
        // SAFETY: CoInitializeEx 无参数前置条件；失败时余额不加一，故不配对 Uninitialize。
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: 与本次 new() 中的成功 CoInitializeEx 严格配对。
            unsafe { CoUninitialize() };
        }
    }
}

/// 默认渲染端点的主音量与静音状态。
pub fn volume_state() -> Option<(f32, bool)> {
    let _guard = ComGuard::new();
    // SAFETY: 所有 COM 调用都返回 Result，逐个 `ok()?` 提前退出；接口指针由 windows-rs 托管。
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let level = volume.GetMasterVolumeLevelScalar().ok()?;
        let muted = volume.GetMute().ok()?.as_bool();
        Some((level.clamp(0.0, 1.0), muted))
    }
}

/// 主显示器亮度（0–100）。台机与部分外接屏不支持，返回 `None`。
pub fn brightness_state() -> Option<u32> {
    // SAFETY: 句柄均在函数内获取并成对释放；`PHYSICAL_MONITOR` 数组长度由系统给出。
    unsafe {
        let point = POINT { x: 0, y: 0 };
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTOPRIMARY);
        let mut count = 0u32;
        GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).ok()?;
        if count == 0 {
            return None;
        }
        let mut buf = vec![PHYSICAL_MONITOR::default(); count as usize];
        GetPhysicalMonitorsFromHMONITOR(monitor, &mut buf).ok()?;
        let mut min = 0u32;
        let mut cur = 0u32;
        let mut max = 0u32;
        let ok = GetMonitorBrightness(buf[0].hPhysicalMonitor, &mut min, &mut cur, &mut max);
        // 句柄用完必须还回系统，否则每次轮询泄漏一个
        for m in &buf {
            let _ = windows::Win32::Devices::Display::DestroyPhysicalMonitor(m.hPhysicalMonitor);
        }
        if ok == 0 || max <= min {
            return None;
        }
        let pct = ((cur.saturating_sub(min)) as f32 / (max - min) as f32 * 100.0).round();
        Some(pct.clamp(0.0, 100.0) as u32)
    }
}

/// 让 `Interface` 导入不被 unused 警告吃掉（`IAudioEndpointVolume` 的 casts 需要它）。
#[allow(dead_code)]
fn _assert_interface_in_scope(v: &IAudioEndpointVolume) -> windows::core::Result<()> {
    v.cast::<windows::core::IUnknown>().map(|_| ())
}
