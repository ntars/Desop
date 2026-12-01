//! 网页壁纸参数（T-M5-05 / T-M5-06）。
//!
//! 壁纸窗口本身就是 WebView2 实例，所以「网页壁纸」只是在里面再套一个
//! `<iframe>`（WebGL 可用，Chromium 的 GPU 合成照常工作）。
//! 后端只做两件事：把本地路径归一化成 `file:///` URL，
//! 以及把鼠标坐标换算成 0–1 的归一值（网页侧不关心物理像素与 DPI）。

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebParams {
    pub url: String,
    /// 是否把鼠标位置转发给网页（交互壁纸）
    pub input: bool,
    /// 允许脚本/同源（本地壁纸通常需要，远程页面也可）
    pub sandbox: &'static str,
}

pub fn params(source: &str, input: bool) -> WebParams {
    WebParams {
        url: normalize(source),
        input,
        // allow-scripts 是必须的；不给 allow-same-origin 以免本地文件读写
        sandbox: "allow-scripts allow-pointer-lock allow-forms",
    }
}

/// 本地路径 → `file:///` URL；已是 URL 的原样返回。
pub fn normalize(source: &str) -> String {
    let s = source.trim();
    if s.starts_with("http://") || s.starts_with("https://") || s.starts_with("file://") {
        return s.to_string();
    }
    let mut p = s.replace('\\', "/");
    // Windows 盘符路径：C:/a/b.html → file:///C:/a/b.html
    if p.len() > 1 && p.as_bytes()[1] == b':' {
        p = format!("file:///{p}");
    } else if p.starts_with('/') {
        p = format!("file://{p}");
    } else {
        p = format!("file:///{p}");
    }
    p.replace(' ', "%20")
}

/// 鼠标位置归一化：物理像素 → 0–1，供网页做视差/交互。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MousePos {
    pub x: f64,
    pub y: f64,
}

pub fn mouse_pos(px: f64, py: f64, width: f64, height: f64) -> MousePos {
    let w = if width <= 0.0 { 1.0 } else { width };
    let h = if height <= 0.0 { 1.0 } else { height };
    MousePos {
        x: (px / w).clamp(0.0, 1.0),
        y: (py / h).clamp(0.0, 1.0),
    }
}

pub fn is_supported(source: &str) -> bool {
    let lower = source.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.ends_with(".html")
        || lower.ends_with(".htm")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_url_is_untouched() {
        assert_eq!(normalize("https://x.test/a?b=1"), "https://x.test/a?b=1");
    }

    #[test]
    fn windows_path_becomes_file_url() {
        assert_eq!(
            normalize(r"C:\Wall Papers\a.html"),
            "file:///C:/Wall%20Papers/a.html"
        );
    }

    #[test]
    fn unix_path_becomes_file_url() {
        assert_eq!(normalize("/home/me/a.html"), "file:///home/me/a.html");
    }

    #[test]
    fn mouse_pos_is_normalized_and_clamped() {
        assert_eq!(
            mouse_pos(960.0, 540.0, 1920.0, 1080.0),
            MousePos { x: 0.5, y: 0.5 }
        );
        assert_eq!(
            mouse_pos(-10.0, 5000.0, 1920.0, 1080.0),
            MousePos { x: 0.0, y: 1.0 }
        );
        assert_eq!(mouse_pos(1.0, 1.0, 0.0, 0.0), MousePos { x: 1.0, y: 1.0 });
    }

    #[test]
    fn supported_sources() {
        assert!(is_supported("https://threejs.org/examples/"));
        assert!(is_supported("/a/b.HTM"));
        assert!(!is_supported("/a/b.png"));
    }
}
