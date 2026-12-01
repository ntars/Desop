//! 静态图渲染参数（T-M5-02）。
//!
//! 真正的绘制在壁纸窗口里：`<img>` 的 `object-fit` 或 `background-image` 的
//! `size/repeat`。后端只负责把「填充模式」翻译成这两组 CSS 值，
//! 这样四种模式的语义只有一处定义，前端与测试都读同一张表。

use serde::Serialize;

use super::FillMode;

/// 一组与渲染框架无关的布局指令。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ImageLayout {
    /// `<img>` 的 `object-fit`
    pub object_fit: &'static str,
    /// `background-size`
    pub background_size: &'static str,
    /// `background-repeat`
    pub background_repeat: &'static str,
    /// 是否用 `<img>`（false = 用 background-image 平铺）
    pub use_img: bool,
}

pub fn layout(fill: FillMode) -> ImageLayout {
    match fill {
        FillMode::Cover => ImageLayout {
            object_fit: "cover",
            background_size: "cover",
            background_repeat: "no-repeat",
            use_img: true,
        },
        FillMode::Contain => ImageLayout {
            object_fit: "contain",
            background_size: "contain",
            background_repeat: "no-repeat",
            use_img: true,
        },
        // 居中：原尺寸、不重复、四周留空
        FillMode::Center => ImageLayout {
            object_fit: "none",
            background_size: "auto",
            background_repeat: "no-repeat",
            use_img: true,
        },
        FillMode::Stretch => ImageLayout {
            object_fit: "fill",
            background_size: "100% 100%",
            background_repeat: "no-repeat",
            use_img: true,
        },
        FillMode::Tile => ImageLayout {
            // 平铺必须走 background：`<img>` 没有 repeat
            object_fit: "none",
            background_size: "auto",
            background_repeat: "repeat",
            use_img: false,
        },
    }
}

/// 支持的静态图扩展名（与 `wp_pick` 的过滤器保持一致）。
pub const EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "png", "webp", "avif", "bmp", "gif"];

pub fn is_supported(source: &str) -> bool {
    let lower = source.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    EXTENSIONS.contains(&ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_is_default_and_uses_img() {
        let l = layout(FillMode::Cover);
        assert_eq!(l.object_fit, "cover");
        assert!(l.use_img);
        assert_eq!(l.background_repeat, "no-repeat");
    }

    #[test]
    fn tile_switches_to_background() {
        let l = layout(FillMode::Tile);
        assert!(!l.use_img, "平铺必须用 background-image");
        assert_eq!(l.background_repeat, "repeat");
        assert_eq!(l.background_size, "auto");
    }

    #[test]
    fn stretch_fills_both_axes() {
        let l = layout(FillMode::Stretch);
        assert_eq!(l.object_fit, "fill");
        assert_eq!(l.background_size, "100% 100%");
    }

    #[test]
    fn detects_supported_extensions_case_insensitively() {
        assert!(is_supported("C:\\Wall\\A.JPG"));
        assert!(is_supported("/x/y.avif"));
        assert!(!is_supported("/x/y.mp4"));
        assert!(!is_supported("/x/noext"));
    }
}
