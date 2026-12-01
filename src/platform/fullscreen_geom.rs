//! 平台无关的几何/换算纯逻辑（T-M1-06 全屏判定、T-M1-07 DPI 换算）。
//!
//! 放在这里的唯一目的：Win32 运行期无法在 macOS 上执行，
//! 但判定规则本身可以、也必须被单测覆盖（手册 §0.5 反谎报：模型「通过」不算证据）。
//! 测试名以 `fullscreen_detect` / `dpi_scale` 开头，对应手册的验收命令
//! `cargo test fullscreen_detect`。

/// 窗口矩形 `(left, top, right, bottom)` 是否覆盖显示器矩形。
///
/// 容差 2px：无边框全屏窗口偶尔差 1px；任务栏可见时最大化窗口下边界会差一整个任务栏高度，
/// 因此不会误判。
pub fn rect_covers(win: (i32, i32, i32, i32), mon: (i32, i32, i32, i32)) -> bool {
    const TOL: i32 = 2;
    let (l, t, r, b) = win;
    let (ml, mt, mr, mb) = mon;
    l <= ml + TOL && t <= mt + TOL && r >= mr - TOL && b >= mb - TOL
}

/// DPI → 缩放系数（96 DPI = 1.0）。
pub fn scale_from_dpi(dpi: u32) -> f64 {
    dpi as f64 / 96.0
}

/// T-M3-07：任务栏的目标可见性——非全屏才隐藏。
///
/// `taskbar::tick` 用它算「这一轮该不该隐藏」，逻辑放这里是为了能在
/// macOS 上被单测覆盖（win32 模块在本地不参与编译，见偏差 4）。
pub fn taskbar_should_hide(fullscreen: bool) -> bool {
    !fullscreen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_detect_full_cover() {
        assert!(rect_covers((0, 0, 2560, 1440), (0, 0, 2560, 1440)));
    }

    #[test]
    fn fullscreen_detect_one_pixel_tolerance() {
        assert!(rect_covers((-1, 0, 2561, 1441), (0, 0, 2560, 1440)));
    }

    #[test]
    fn fullscreen_detect_windowed_is_false() {
        assert!(!rect_covers((100, 100, 1200, 900), (0, 0, 2560, 1440)));
    }

    #[test]
    fn fullscreen_detect_maximized_on_workarea_is_false() {
        // 任务栏高 48px：最大化窗口下边界 1392 < 1440-2
        assert!(!rect_covers((0, 0, 2560, 1392), (0, 0, 2560, 1440)));
    }

    #[test]
    fn fullscreen_detect_secondary_monitor_negative_origin() {
        assert!(rect_covers((-1920, 0, 0, 1080), (-1920, 0, 0, 1080)));
    }

    #[test]
    fn fullscreen_detect_partial_width_is_false() {
        assert!(!rect_covers((0, 0, 1280, 1440), (0, 0, 2560, 1440)));
    }

    #[test]
    fn taskbar_hides_except_in_fullscreen() {
        // 手册 T-M3-07：全屏应用时任务栏要临时恢复，否则游戏里看不到任务栏、
        // 也没法切出去；退出全屏要立刻收回。
        assert!(!taskbar_should_hide(true));
        assert!(taskbar_should_hide(false));
    }

    #[test]
    fn dpi_scale_common_values() {
        assert!((scale_from_dpi(96) - 1.0).abs() < f64::EPSILON);
        assert!((scale_from_dpi(120) - 1.25).abs() < f64::EPSILON);
        assert!((scale_from_dpi(144) - 1.5).abs() < f64::EPSILON);
        assert!((scale_from_dpi(192) - 2.0).abs() < f64::EPSILON);
    }
}
