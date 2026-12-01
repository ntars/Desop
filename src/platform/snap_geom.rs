//! 吸附几何（T-M4-12）：平台无关的矩形数学。
//!
//! 纯逻辑必须留在这里，不要写进 `#[cfg(windows)]`：macOS 上跑 `cargo test` 时
//! win32 模块根本不编译，写在里面等于零覆盖（M1 踩过一次，见 ERRORS.md）。

use crate::platform::SnapZone;

/// 物理像素矩形（Win32 的坐标系，左上角原点）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub const fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
}

/// 拖到边缘多近算「贴边」（物理像素，调用方已按 DPI 换算）。
pub const SNAP_EDGE: i32 = 8;

/// 光标落在工作区里 → 该吸到哪个区。
///
/// 四角优先于半边：贴着左上角拖动时，用户想要的是四分之一而不是左半屏——
/// 半屏会把窗口铺到整个左半边，把「角」这一层意图吃掉。
pub fn zone_for_cursor(cx: i32, cy: i32, work: Rect, edge: i32) -> Option<SnapZone> {
    let edge = edge.max(0);
    let left = cx <= work.x + edge;
    let right = cx >= work.right() - edge;
    let top = cy <= work.y + edge;
    let bottom = cy >= work.bottom() - edge;

    match (left, right, top, bottom) {
        (true, _, true, _) => Some(SnapZone::TopLeft),
        (true, _, _, true) => Some(SnapZone::BottomLeft),
        (_, true, true, _) => Some(SnapZone::TopRight),
        (_, true, _, true) => Some(SnapZone::BottomRight),
        (true, _, _, _) => Some(SnapZone::LeftHalf),
        (_, true, _, _) => Some(SnapZone::RightHalf),
        (_, _, true, _) => Some(SnapZone::TopHalf),
        (_, _, _, true) => Some(SnapZone::BottomHalf),
        _ => None,
    }
}

/// 吸附目标矩形。工作区已排除任务栏（`GetMonitorInfoW().rcWork`）。
pub fn zone_rect(zone: SnapZone, work: Rect) -> Rect {
    let half_w = work.w / 2;
    let half_h = work.h / 2;
    match zone {
        SnapZone::LeftHalf => Rect::new(work.x, work.y, half_w, work.h),
        SnapZone::RightHalf => Rect::new(work.x + half_w, work.y, work.w - half_w, work.h),
        SnapZone::TopHalf => Rect::new(work.x, work.y, work.w, half_h),
        SnapZone::BottomHalf => Rect::new(work.x, work.y + half_h, work.w, work.h - half_h),
        SnapZone::TopLeft => Rect::new(work.x, work.y, half_w, half_h),
        SnapZone::TopRight => Rect::new(work.x + half_w, work.y, work.w - half_w, half_h),
        SnapZone::BottomLeft => Rect::new(work.x, work.y + half_h, half_w, work.h - half_h),
        SnapZone::BottomRight => Rect::new(
            work.x + half_w,
            work.y + half_h,
            work.w - half_w,
            work.h - half_h,
        ),
    }
}

/// 窗口是不是已经在该 zone 的位置上（避免重复 SetWindowPos 导致动画抖动）。
pub fn already_snapped(win: Rect, zone: SnapZone, work: Rect) -> bool {
    let want = zone_rect(zone, work);
    (win.x - want.x).abs() <= 2
        && (win.y - want.y).abs() <= 2
        && (win.w - want.w).abs() <= 4
        && (win.h - want.h).abs() <= 4
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Rect {
        Rect::new(0, 0, 1920, 1040)
    }

    #[test]
    fn halves_and_quarters_tile_the_work_area() {
        assert_eq!(
            zone_rect(SnapZone::LeftHalf, work()),
            Rect::new(0, 0, 960, 1040)
        );
        assert_eq!(
            zone_rect(SnapZone::RightHalf, work()),
            Rect::new(960, 0, 960, 1040)
        );
        assert_eq!(
            zone_rect(SnapZone::BottomLeft, work()),
            Rect::new(0, 520, 960, 520)
        );
        assert_eq!(
            zone_rect(SnapZone::BottomRight, work()),
            Rect::new(960, 520, 960, 520)
        );
    }

    #[test]
    fn odd_width_leaves_no_gap() {
        let w = Rect::new(0, 0, 1921, 1081);
        let l = zone_rect(SnapZone::LeftHalf, w);
        let r = zone_rect(SnapZone::RightHalf, w);
        assert_eq!(l.right(), r.x, "左半屏右边界必须与右半屏左边界重合");
        assert_eq!(r.right(), w.right(), "右半屏必须铺到工作区右边界");
    }

    #[test]
    fn corner_beats_half_edge() {
        let w = work();
        assert_eq!(zone_for_cursor(2, 3, w, 8), Some(SnapZone::TopLeft));
        assert_eq!(zone_for_cursor(2, 1038, w, 8), Some(SnapZone::BottomLeft));
        assert_eq!(zone_for_cursor(1918, 3, w, 8), Some(SnapZone::TopRight));
        assert_eq!(zone_for_cursor(2, 500, w, 8), Some(SnapZone::LeftHalf));
        assert_eq!(zone_for_cursor(1918, 500, w, 8), Some(SnapZone::RightHalf));
        assert_eq!(zone_for_cursor(960, 2, w, 8), Some(SnapZone::TopHalf));
    }

    #[test]
    fn middle_of_screen_does_not_snap() {
        assert_eq!(zone_for_cursor(960, 520, work(), 8), None);
    }

    #[test]
    fn already_snapped_tolerates_rounding() {
        let w = work();
        let mut win = zone_rect(SnapZone::LeftHalf, w);
        assert!(already_snapped(win, SnapZone::LeftHalf, w));
        win.x += 1;
        win.w += 3;
        assert!(already_snapped(win, SnapZone::LeftHalf, w));
        win.w -= 100;
        assert!(!already_snapped(win, SnapZone::LeftHalf, w));
    }

    #[test]
    fn negative_origin_secondary_monitor() {
        let w = Rect::new(-1920, 0, 1920, 1040);
        assert_eq!(
            zone_rect(SnapZone::LeftHalf, w),
            Rect::new(-1920, 0, 960, 1040)
        );
        assert_eq!(
            zone_rect(SnapZone::RightHalf, w),
            Rect::new(-960, 0, 960, 1040)
        );
        assert_eq!(zone_for_cursor(-1918, 500, w, 8), Some(SnapZone::LeftHalf));
    }
}
