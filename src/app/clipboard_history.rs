//! 剪贴板历史（§6.15）。
//!
//! 设计取舍：
//! - **只在内存里**，退出即清空。剪贴板历史天然含密码、验证码、私钥，
//!   落盘就变成一台机器上的明文密码本；手册也没要求持久化。
//! - **轮询靠序列号**：`GetClipboardSequenceNumber` 每次内容变化 +1，
//!   700ms 看一眼序号，比每轮都读全文便宜；序号没变就整轮不做。
//! - **密码类直接跳过**：密码管理器会挂 `ExcludeClipboardContentFromMonitorProcessing`，
//!   带这个格式的剪贴板一律不进历史（[`crate::platform::clipboard_ignore_marked`]）。
//! - **去重靠文本哈希**：同一段文本再次复制只把它提到最前，不新增第二条。
//! - **置顶不受容量淘汰影响**：用户钉住的东西必须留到最后。

use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// 历史条数上限（含置顶）。
pub const MAX_ENTRIES: usize = 60;
/// 单条文本上限：超过就截断（再长也不适合在面板里看）。
pub const MAX_TEXT_CHARS: usize = 20_000;
/// 轮询间隔。
pub const POLL_MS: u64 = 700;

/// 一条历史。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// 稳定 id（= 文本哈希），前端 key 与置顶/删除都用它
    pub id: u64,
    pub text: String,
    pub pinned: bool,
    /// Unix 毫秒
    pub ts: u64,
    /// 字符数（前端显示「1.2K 字符」）
    pub chars: usize,
}

/// 文本 → 稳定 id。
pub fn hash_text(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// 纯逻辑核心：一个按「置顶在前、其余按时间倒序」维护的列表。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct History {
    pub entries: Vec<Entry>,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    /// 插入一条。返回是否真的新增（去重时返回 false）。
    ///
    /// 规则：
    /// - 空白文本丢弃；
    /// - 已存在 → 更新时间戳并置顶到该分组的第一位；
    /// - 超过 [`MAX_ENTRIES`] → 丢最旧的**未置顶**条目；全置顶时丢最旧的置顶条目。
    pub fn push(&mut self, text: &str, now: u64, pinned: bool) -> bool {
        let text = text.trim_end_matches(['\r', '\n']).trim();
        if text.is_empty() {
            return false;
        }
        let clipped: String = if text.chars().count() > MAX_TEXT_CHARS {
            text.chars().take(MAX_TEXT_CHARS).collect()
        } else {
            text.to_string()
        };
        let id = hash_text(&clipped);

        if let Some(ix) = self.entries.iter().position(|e| e.id == id) {
            let keep_pinned = self.entries[ix].pinned || pinned;
            self.entries[ix].ts = now;
            if pinned {
                self.entries[ix].pinned = keep_pinned;
            }
            // 提到所属分组最前
            let e = self.entries.remove(ix);
            self.reinsert(e);
            return false;
        }

        let entry = Entry {
            id,
            chars: clipped.chars().count(),
            text: clipped,
            pinned,
            ts: now,
        };
        self.reinsert(entry);
        self.evict();
        true
    }

    fn reinsert(&mut self, e: Entry) {
        if e.pinned {
            self.entries.insert(0, e);
            return;
        }
        // 非置顶区按 ts 倒序插入。不能直接插到非置顶区头部：
        // 取消置顶的「旧」条目会因此跳到最新位置。
        let first_unpinned = self
            .entries
            .iter()
            .position(|x| !x.pinned)
            .unwrap_or(self.entries.len());
        let mut at = first_unpinned;
        for (i, x) in self.entries.iter().enumerate().skip(first_unpinned) {
            if x.ts <= e.ts {
                at = i;
                break;
            }
            at = i + 1;
        }
        self.entries.insert(at, e);
    }

    fn evict(&mut self) {
        while self.entries.len() > MAX_ENTRIES {
            // 从尾部往前找第一条未置顶的；都没有就丢最后一条
            let victim = self
                .entries
                .iter()
                .rposition(|e| !e.pinned)
                .unwrap_or(self.entries.len() - 1);
            self.entries.remove(victim);
        }
    }

    pub fn pin(&mut self, id: u64, pinned: bool) -> bool {
        let Some(ix) = self.entries.iter().position(|e| e.id == id) else {
            return false;
        };
        let mut e = self.entries.remove(ix);
        e.pinned = pinned;
        self.reinsert(e);
        true
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        before != self.entries.len()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// 搜索（大小写不敏感，匹配原文）。
    pub fn search(&self, q: &str) -> Vec<Entry> {
        let q = q.trim().to_lowercase();
        if q.is_empty() {
            return self.entries.clone();
        }
        self.entries
            .iter()
            .filter(|e| e.text.to_lowercase().contains(&q))
            .cloned()
            .collect()
    }
}

static HIST: Mutex<Option<History>> = Mutex::new(None);
static LAST_SEQ: Mutex<u32> = Mutex::new(0);

fn with_hist<R>(f: impl FnOnce(&mut History) -> R) -> R {
    let mut g = HIST.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(History::new))
}

pub fn snapshot() -> History {
    with_hist(|h| h.clone())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 抓一次剪贴板。返回是否新增。密码类（带忽略标记）直接跳过。
pub fn capture_once() -> bool {
    if crate::platform::clipboard_ignore_marked() {
        return false;
    }
    let Some(text) = crate::platform::read_clipboard_text() else {
        return false;
    };
    with_hist(|h| h.push(&text, now_ms(), false))
}

/// 轮询线程。序号没变就什么都不做。
pub fn spawn_watch(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
        let seq = crate::platform::clipboard_sequence();
        let changed = {
            let mut last = LAST_SEQ.lock().unwrap_or_else(|e| e.into_inner());
            if *last == seq {
                false
            } else {
                *last = seq;
                true
            }
        };
        if !changed {
            continue;
        }
        if capture_once() {
            let _ = app.emit(
                "clip:new",
                serde_json::json!({ "count": snapshot().entries.len() }),
            );
        }
    });
}

// ───────────── 命令 ─────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipView {
    pub entries: Vec<Entry>,
    pub max: usize,
}

#[tauri::command]
pub fn clip_state(query: Option<String>) -> Result<String, String> {
    let h = snapshot();
    let entries = match query.as_deref() {
        Some(q) if !q.trim().is_empty() => h.search(q),
        _ => h.entries,
    };
    serde_json::to_string(&ClipView {
        entries,
        max: MAX_ENTRIES,
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clip_pin(id: u64, pinned: bool) -> Result<String, String> {
    with_hist(|h| h.pin(id, pinned));
    clip_state(None)
}

#[tauri::command]
pub fn clip_remove(id: u64) -> Result<String, String> {
    with_hist(|h| h.remove(id));
    clip_state(None)
}

#[tauri::command]
pub fn clip_clear() -> Result<String, String> {
    with_hist(|h| h.clear());
    clip_state(None)
}

/// 把某条写回剪贴板（§6.15「点击回填」）。
///
/// 写回后要**吞掉自己造成的这次变化**：不更新 `LAST_SEQ` 的话，
/// 下一轮轮询会把它当成「用户复制了新东西」，把同一条再提到最前。
#[tauri::command]
pub fn clip_use(id: u64) -> Result<(), String> {
    let text = with_hist(|h| {
        h.entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.text.clone())
    });
    let Some(text) = text else {
        return Err("这条历史已经不在了".into());
    };
    crate::platform::write_clipboard_text(&text).map_err(|e| format!("写剪贴板失败：{e}"))?;
    // 同步序列号，避免自己写的内容被当成新复制
    let seq = crate::platform::clipboard_sequence();
    let mut last = LAST_SEQ.lock().unwrap_or_else(|e| e.into_inner());
    *last = seq;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_dedupes_and_moves_to_front() {
        let mut h = History::new();
        assert!(h.push("a", 1, false));
        assert!(h.push("b", 2, false));
        assert!(!h.push("a", 3, false), "同一段文本再来一次只更新时间");
        assert_eq!(h.entries[0].text, "a", "再次复制要回到最前");
        assert_eq!(h.entries.len(), 2);
    }

    #[test]
    fn same_text_twice_does_not_grow() {
        let mut h = History::new();
        h.push("重复", 1, false);
        h.push("别的", 2, false);
        assert!(!h.push("重复", 3, false));
        assert_eq!(h.entries.len(), 2);
        assert_eq!(h.entries[0].text, "重复", "再次复制要回到最前");
        assert_eq!(h.entries[0].ts, 3, "时间戳要更新");
    }

    #[test]
    fn pinned_stay_at_top_regardless_of_time() {
        let mut h = History::new();
        h.push("旧的", 1, false);
        h.push("钉住", 2, true);
        h.push("新的", 3, false);
        assert_eq!(h.entries[0].text, "钉住");
        assert_eq!(h.entries[1].text, "新的");
        assert_eq!(h.entries[2].text, "旧的");
    }

    #[test]
    fn capacity_evicts_oldest_unpinned_only() {
        let mut h = History::new();
        h.push("keep", 0, true);
        for i in 0..MAX_ENTRIES + 5 {
            h.push(&format!("t{i}"), i as u64 + 1, false);
        }
        assert_eq!(h.entries.len(), MAX_ENTRIES);
        assert!(
            h.entries.iter().any(|e| e.text == "keep"),
            "置顶项不能被容量挤掉"
        );
        assert!(
            !h.entries.iter().any(|e| e.text == "t0"),
            "最旧的未置顶项先走"
        );
    }

    #[test]
    fn blank_text_is_ignored() {
        let mut h = History::new();
        assert!(!h.push("   ", 1, false));
        assert!(!h.push("\r\n\t", 1, false));
        assert!(h.entries.is_empty());
    }

    #[test]
    fn trailing_newlines_are_trimmed_so_copies_compare_equal() {
        let mut h = History::new();
        h.push("echo hi", 1, false);
        assert!(!h.push("echo hi\n", 2, false), "带换行的同一条不该算新内容");
        assert_eq!(h.entries.len(), 1);
    }

    #[test]
    fn long_text_is_clipped() {
        let mut h = History::new();
        let long = "字".repeat(MAX_TEXT_CHARS + 100);
        h.push(&long, 1, false);
        assert_eq!(h.entries[0].chars, MAX_TEXT_CHARS);
        assert_eq!(h.entries[0].text.chars().count(), MAX_TEXT_CHARS);
    }

    #[test]
    fn pin_and_unpin_reorders() {
        let mut h = History::new();
        h.push("a", 1, false);
        h.push("b", 2, false);
        let id = h.entries[1].id;
        assert!(h.pin(id, true));
        assert_eq!(h.entries[0].text, "a");
        assert!(h.pin(id, false));
        assert_eq!(h.entries[0].text, "b", "取消置顶后按时间倒序排回去");
    }

    #[test]
    fn remove_and_clear() {
        let mut h = History::new();
        h.push("x", 1, false);
        let id = h.entries[0].id;
        assert!(h.remove(id));
        assert!(!h.remove(id), "删两次第二次该返回 false");
        h.push("y", 2, false);
        h.clear();
        assert!(h.entries.is_empty());
    }

    #[test]
    fn search_is_case_insensitive_and_covers_text() {
        let mut h = History::new();
        h.push("https://Example.COM/Path", 1, false);
        h.push("别的", 2, false);
        assert_eq!(h.search("example").len(), 1);
        assert_eq!(h.search("").len(), 2, "空查询返回全部");
        assert_eq!(h.search("zzz").len(), 0);
    }

    #[test]
    fn hash_is_stable_for_same_text() {
        assert_eq!(hash_text("abc"), hash_text("abc"));
        assert_ne!(hash_text("abc"), hash_text("abd"));
    }
}
