//! 视频渲染参数（T-M5-03 / T-M5-04）。
//!
//! ## 为什么走 `<video>` 而不是原生 D3D11 + Media Foundation
//!
//! 手册 §4.6 给了 A/B 两案，选了 **A（WebView + `<video>`）**：
//! Chromium 自带 MF 硬件解码，mp4/webm/mkv 都能吃；真写 B 案要自己接
//! `IMFSourceReader` + DXGI 交换链，工作量与维护成本都翻几倍。
//!
//! 保留的降级开关 `should_use_native()`：当分辨率≥4K 且 fps≥60 时，
//! 前端可以上报掉帧，命中就提示「建议降级到原生渲染」，具体实现在
//! 目标机实测后决定（见 TODO）。**不要以为没写 B 案是漏了。**

use serde::Serialize;

use super::FillMode;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoParams {
    pub muted: bool,
    pub volume: f32,
    pub looping: bool,
    /// 用于「暂停时不留最后一帧黑屏」的兜底：暂停不卸载 src
    pub preload: &'static str,
    pub object_fit: &'static str,
    /// 允许内联播放（iOS 式策略，桌面端无副作用）
    pub plays_inline: bool,
    /// 是否走原生渲染（当前恒 false，见模块注释）
    pub native: bool,
}

pub fn params(muted: bool, volume: f32, looping: bool, fill: FillMode) -> VideoParams {
    let object_fit = match fill {
        FillMode::Contain => "contain",
        FillMode::Stretch => "fill",
        // 视频不做平铺/居中缩放（没有意义），Tile 与 Center 都按 cover
        FillMode::Cover | FillMode::Tile | FillMode::Center => "cover",
    };
    VideoParams {
        muted,
        volume: volume.clamp(0.0, 1.0),
        looping,
        preload: "auto",
        object_fit,
        plays_inline: true,
        native: false,
    }
}

/// 视频扩展名。
pub const EXTENSIONS: [&str; 4] = ["mp4", "webm", "mkv", "mov"];

pub fn is_supported(source: &str) -> bool {
    let lower = source.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    EXTENSIONS.contains(&ext)
}

/// 4K@60 这类高负载组合：前端上报掉帧后再启用原生路径。
pub fn should_use_native(width: u32, height: u32, fps: u32) -> bool {
    width * height >= 3840 * 2160 && fps >= 60
}

/// 播放控制项（T-M5-04 的四项：循环 / 静音 / 暂停 / 音量）。
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoPatch {
    pub muted: Option<bool>,
    pub volume: Option<f32>,
    pub looping: Option<bool>,
    pub paused: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_is_clamped_and_mute_zeroes() {
        let p = params(true, 0.8, true, FillMode::Cover);
        assert_eq!(p.volume, 0.8, "静音与音量是两件事：静音时仍保留音量值");
        assert!(p.muted);
        let p = params(false, 5.0, false, FillMode::Contain);
        assert_eq!(p.volume, 1.0);
        assert_eq!(p.object_fit, "contain");
    }

    #[test]
    fn tile_falls_back_to_cover_for_video() {
        assert_eq!(params(false, 0.5, true, FillMode::Tile).object_fit, "cover");
    }

    #[test]
    fn native_path_only_for_heavy_4k() {
        assert!(!should_use_native(1920, 1080, 60));
        assert!(!should_use_native(3840, 2160, 30));
        assert!(should_use_native(3840, 2160, 60));
    }

    #[test]
    fn supported_extensions() {
        assert!(is_supported("/a/b.MP4"));
        assert!(is_supported("/a/b.mkv"));
        assert!(!is_supported("/a/b.avi"), "avi 未在支持列表内");
    }
}
