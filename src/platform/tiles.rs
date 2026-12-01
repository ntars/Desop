//! 预设磁贴布局（T-M4-13）：把工作区切成 N 个格子。
//!
//! 六种预设覆盖手册要求；格子之间的缝隙由 `gap` 控制（物理像素，拖窗口时不出现
//! 两窗口边框叠在一起的糊边）。

use super::snap_geom::Rect;

/// `(id, 中文名, 格子数)`。
pub const LAYOUTS: &[(&str, &str, usize)] = &[
    ("two_cols", "左右两列", 2),
    ("three_cols", "三列", 3),
    ("two_rows", "上下两行", 2),
    ("grid_2x2", "四宫格", 4),
    ("left_main", "左主窗 + 右两小", 3),
    ("main_focus", "中间主窗 + 两侧", 3),
];

pub fn layout_name(id: &str) -> &'static str {
    LAYOUTS
        .iter()
        .find(|(lid, _, _)| *lid == id)
        .map(|(_, name, _)| *name)
        .unwrap_or("未知布局")
}

/// 按布局切分工作区。未知 id 回退到 `two_cols`，保证调用方永远拿到可用的格子。
///
/// 切分时不留缝（格子紧贴），最后统一向内收半条缝——这样缝只出现在格子之间，
/// 工作区最外沿不会凭空多出半条缝。
pub fn layout_rects(id: &str, work: Rect, gap: i32) -> Vec<Rect> {
    let gap = gap.max(0);
    let half_gap = gap / 2;
    let rects = match id {
        "three_cols" => split_cols(work, &[1, 1, 1], 0),
        "two_rows" => split_rows(work, &[1, 1], 0),
        "grid_2x2" => {
            let rows = split_rows(work, &[1, 1], 0);
            let mut out = Vec::with_capacity(4);
            for r in rows {
                out.extend(split_cols(r, &[1, 1], 0));
            }
            out
        }
        "left_main" => {
            let cols = split_cols(work, &[2, 1], 0);
            let mut out = vec![cols[0]];
            out.extend(split_rows(cols[1], &[1, 1], 0));
            out
        }
        "main_focus" => {
            let cols = split_cols(work, &[1, 2, 1], 0);
            vec![cols[0], cols[1], cols[2]]
        }
        // "two_cols" 与未知 id
        _ => split_cols(work, &[1, 1], 0),
    };
    rects.into_iter().map(|r| inset(r, half_gap)).collect()
}

fn split_cols(work: Rect, weights: &[i32], gap: i32) -> Vec<Rect> {
    let total: i32 = weights.iter().sum();
    let usable = work.w - gap * (weights.len() as i32 - 1);
    let mut x = work.x;
    let mut out = Vec::with_capacity(weights.len());
    for (i, w) in weights.iter().enumerate() {
        // 最后一格直接顶到右边界，避免整除误差留 1px 缝
        let width = if i + 1 == weights.len() {
            work.right() - x
        } else {
            usable * w / total
        };
        out.push(Rect::new(x, work.y, width, work.h));
        x += width + gap;
    }
    out
}

fn split_rows(work: Rect, weights: &[i32], gap: i32) -> Vec<Rect> {
    let total: i32 = weights.iter().sum();
    let usable = work.h - gap * (weights.len() as i32 - 1);
    let mut y = work.y;
    let mut out = Vec::with_capacity(weights.len());
    for (i, h) in weights.iter().enumerate() {
        let height = if i + 1 == weights.len() {
            work.bottom() - y
        } else {
            usable * h / total
        };
        out.push(Rect::new(work.x, y, work.w, height));
        y += height + gap;
    }
    out
}

fn inset(r: Rect, by: i32) -> Rect {
    if by <= 0 {
        return r;
    }
    Rect::new(
        r.x + by,
        r.y + by,
        (r.w - by * 2).max(1),
        (r.h - by * 2).max(1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Rect {
        Rect::new(0, 0, 1920, 1040)
    }

    #[test]
    fn every_layout_fills_its_expected_cell_count() {
        for (id, _, n) in LAYOUTS {
            let rects = layout_rects(id, work(), 8);
            assert_eq!(rects.len(), *n, "{id} 的格子数应为 {n}");
        }
    }

    #[test]
    fn cells_never_overlap() {
        for (id, _, _) in LAYOUTS {
            for gap in [0, 8, 20] {
                let rects = layout_rects(id, work(), gap);
                for (i, a) in rects.iter().enumerate() {
                    for b in rects.iter().skip(i + 1) {
                        let overlap_x = a.x < b.right() && b.x < a.right();
                        let overlap_y = a.y < b.bottom() && b.y < a.bottom();
                        assert!(
                            !(overlap_x && overlap_y),
                            "{id} gap={gap} 的格子 {a:?} 与 {b:?} 重叠"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn cells_stay_inside_work_area() {
        for (id, _, _) in LAYOUTS {
            for r in layout_rects(id, work(), 8) {
                assert!(r.x >= 0 && r.y >= 0, "{id} 出界：{r:?}");
                assert!(r.right() <= 1920 && r.bottom() <= 1040, "{id} 出界：{r:?}");
                assert!(r.w > 0 && r.h > 0, "{id} 空格子：{r:?}");
            }
        }
    }

    #[test]
    fn unknown_layout_falls_back_to_two_cols() {
        assert_eq!(
            layout_rects("nope", work(), 0),
            layout_rects("two_cols", work(), 0)
        );
    }

    #[test]
    fn gap_is_between_cells_not_outside() {
        let rects = layout_rects("two_cols", work(), 16);
        assert_eq!(rects[0].right() + 16, rects[1].x, "两格之间应正好 16px 缝");
        assert_eq!(rects[0].x, 8, "最左侧应只收半条缝");
        assert_eq!(rects[1].right(), 1912, "最右侧应只收半条缝");
    }

    #[test]
    fn left_main_gives_wide_leader() {
        let rects = layout_rects("left_main", work(), 0);
        assert!(rects[0].w > rects[1].w, "主窗应比右侧小窗宽");
        assert_eq!(rects[0].h, 1040);
        assert_eq!(rects[1].h + rects[2].h, 1040);
    }
}
