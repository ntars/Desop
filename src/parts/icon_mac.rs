//! 图标 mac 化（T-M2-03 / D-15）。纯逻辑，可无 Win32 单测。
//!
//! 算法（手册 §6.2）：
//! 1. 提取原图（16×16 ~ 256×256 都可能）
//! 2. 小于 128 时用 **Lanczos3** 放大到 128（最近邻有锯齿，双线性发糊）
//! 3. 圆角遮罩：半径 = 尺寸 × 0.22（128 → 28px）
//! 4. 阴影由前端 CSS 实现（`filter: drop-shadow(0 2px 4px rgba(0,0,0,.2))`），
//!    因为阴影需要跟 Dock 的背景合成，放在 Rust 侧会多一层 alpha 混合且不可缩放
//!
//! 失败降级（R-DES-15）：提取不到图标时用程序名首字母生成的色块。

use image::{imageops::FilterType, Rgba, RgbaImage};

/// 统一的目标边长。
pub const TARGET: u32 = 128;

/// 圆角半径 = 边长 × 0.22。
pub fn corner_radius(size: u32) -> u32 {
    (size as f64 * 0.22).round() as u32
}

/// 是否需要 Lanczos 放大（小于目标边长）。
pub fn needs_upscale(w: u32, h: u32) -> bool {
    w < TARGET || h < TARGET
}

/// 圆角矩形的边缘覆盖率（0–255），支持 1px 抗锯齿。
///
/// 以像素中心 `(x+0.5, y+0.5)` 到圆角圆心距离与半径比较。
pub fn corner_alpha(x: u32, y: u32, w: u32, h: u32, r: u32) -> u8 {
    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
    let (wf, hf, rf) = (w as f64, h as f64, r as f64);
    if rf <= 0.0 {
        return 255;
    }
    // 四个角落的圆心
    let cx = if px < rf {
        rf
    } else if px > wf - rf {
        wf - rf
    } else {
        px // 处于直边区，水平方向不受限
    };
    let cy = if py < rf {
        rf
    } else if py > hf - rf {
        hf - rf
    } else {
        py
    };
    let dx = px - cx;
    let dy = py - cy;
    if dx == 0.0 && dy == 0.0 {
        return 255;
    }
    let d = (dx * dx + dy * dy).sqrt();
    // 距离半径 0.5px 内做线性过渡
    let cov = (rf + 0.5 - d).clamp(0.0, 1.0);
    (cov * 255.0).round() as u8
}

/// 就地套圆角遮罩（乘 alpha，保留原色）。
pub fn apply_rounded_mask(img: &mut RgbaImage, radius: u32) {
    let (w, h) = img.dimensions();
    for y in 0..h {
        for x in 0..w {
            let a = corner_alpha(x, y, w, h, radius);
            let p = img.get_pixel_mut(x, y);
            let scaled = (p[3] as u16 * a as u16 / 255) as u8;
            p[3] = scaled;
        }
    }
}

/// 缩放到 128×128（保持比例、居中留白）+ 圆角。
pub fn macify(img: RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let scaled = if needs_upscale(w, h) {
        image::imageops::resize(&img, TARGET, TARGET, FilterType::Lanczos3)
    } else if w != TARGET || h != TARGET {
        // 大于 128：等比缩到能放进 128 方框，再居中贴到透明画布
        let ratio = (TARGET as f64 / w.max(h) as f64).min(1.0);
        let nw = ((w as f64 * ratio).round() as u32).max(1);
        let nh = ((h as f64 * ratio).round() as u32).max(1);
        let small = image::imageops::resize(&img, nw, nh, FilterType::Lanczos3);
        let mut canvas = RgbaImage::new(TARGET, TARGET);
        let ox = (TARGET - nw) / 2;
        let oy = (TARGET - nh) / 2;
        image::imageops::overlay(&mut canvas, &small, ox as i64, oy as i64);
        canvas
    } else {
        img
    };
    let mut out = scaled;
    apply_rounded_mask(&mut out, corner_radius(TARGET));
    out
}

/// 降级图标：由种子字符串生成稳定的色块（同名永远同色）。
pub fn placeholder_icon(seed: &str) -> RgbaImage {
    let hue = (fnv1a(seed) % 360) as f32;
    let (r, g, b) = hsl_to_rgb(hue, 0.62, 0.52);
    let mut img = RgbaImage::from_pixel(TARGET, TARGET, Rgba([r, g, b, 255]));
    apply_rounded_mask(&mut img, corner_radius(TARGET));
    img
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - ((hp % 2.0) - 1.0).abs());
    let (r1, g1, b1) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let f = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    (f(r1), f(g1), f(b1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radius_is_22_percent() {
        assert_eq!(corner_radius(128), 28);
        assert_eq!(corner_radius(50), 11);
        assert_eq!(corner_radius(0), 0);
    }

    #[test]
    fn center_is_opaque_and_corners_transparent() {
        let (w, h, r) = (128, 128, 28);
        assert_eq!(corner_alpha(w / 2, h / 2, w, h, r), 255);
        assert_eq!(corner_alpha(0, 0, w, h, r), 0);
        assert_eq!(corner_alpha(w - 1, 0, w, h, r), 0);
        assert_eq!(corner_alpha(0, h - 1, w, h, r), 0);
        assert_eq!(corner_alpha(w - 1, h - 1, w, h, r), 0);
    }

    #[test]
    fn edge_midpoint_is_opaque() {
        let (w, h, r) = (128, 128, 28);
        assert_eq!(corner_alpha(64, 0, w, h, r), 255);
        assert_eq!(corner_alpha(0, 64, w, h, r), 255);
    }

    #[test]
    fn zero_radius_keeps_everything() {
        assert_eq!(corner_alpha(0, 0, 16, 16, 0), 255);
    }

    #[test]
    fn macify_produces_128_square_with_cut_corners() {
        let src = RgbaImage::from_pixel(32, 32, Rgba([10, 20, 30, 255]));
        let out = macify(src);
        assert_eq!(out.dimensions(), (128, 128));
        assert_eq!(out.get_pixel(0, 0)[3], 0, "左上角必须透明");
        assert_eq!(out.get_pixel(64, 64)[3], 255, "中心必须不透明");
    }

    #[test]
    fn macify_shrinks_oversized_icons() {
        let src = RgbaImage::from_pixel(256, 256, Rgba([200, 100, 50, 255]));
        let out = macify(src);
        assert_eq!(out.dimensions(), (128, 128));
        assert_eq!(out.get_pixel(64, 64)[3], 255);
    }

    #[test]
    fn placeholder_is_deterministic() {
        let a = placeholder_icon("notepad.exe");
        let b = placeholder_icon("notepad.exe");
        let c = placeholder_icon("mspaint.exe");
        assert_eq!(a.as_raw(), b.as_raw());
        assert_ne!(a.as_raw(), c.as_raw());
    }
}
