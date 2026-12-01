//! 文件托盘（T-M4-06）：拖入暂存、批量拖出、zip 打包。
//!
//! 暂存是**进程内**的：这是一块「中转台」，重启还留着反而危险（用户以为文件已经
//! 挪走了）。所以不落盘，只在内存里存路径。
//!
//! 「批量拖出」在 Windows 上要做真正的拖放需要实现 `IDataObject`/`IDropSource` 并
//! 进入 `DoDragDrop` 模态循环；这里的落地方式是两条路：
//! 1. 复制到剪贴板（`CF_HDROP`），可以在资源管理器里直接 Ctrl+V（见 `platform::clipboard`）
//! 2. zip 打包成一个文件，方便整体搬运/发送

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShelfItem {
    pub path: String,
    pub name: String,
    /// 目录为 0
    pub size: u64,
    pub added_ms: u64,
}

static ITEMS: Mutex<Vec<ShelfItem>> = Mutex::new(Vec::new());
static SIZE_CACHE_LIMIT: usize = 200;
static ADDED_SEQ: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn make_item(path: &str) -> Option<ShelfItem> {
    let p = Path::new(path);
    if !p.exists() {
        return None;
    }
    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string());
    let size = if p.is_file() {
        std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };
    Some(ShelfItem {
        path: path.to_string(),
        name,
        size,
        // 用序号兜底同毫秒多次添加的排序稳定性
        added_ms: now_ms() + ADDED_SEQ.fetch_add(1, Ordering::Relaxed),
    })
}

/// 去重后追加，返回最新列表。
pub fn add(paths: &[String]) -> Vec<ShelfItem> {
    let mut buf = ITEMS.lock();
    for raw in paths {
        let Some(item) = make_item(raw.trim().trim_matches('"')) else {
            continue;
        };
        if buf.iter().any(|i| i.path == item.path) {
            continue;
        }
        buf.push(item);
    }
    buf.clone()
}

pub fn list() -> Vec<ShelfItem> {
    ITEMS.lock().clone()
}

pub fn remove(path: &str) -> Vec<ShelfItem> {
    let mut buf = ITEMS.lock();
    buf.retain(|i| i.path != path);
    buf.clone()
}

pub fn clear() -> Vec<ShelfItem> {
    ITEMS.lock().clear();
    Vec::new()
}

/// 打包成 zip；`dest` 为空时写到临时目录。
///
/// 重名文件按 `名字 (1).ext` 递增，避免 zip 里覆盖。
pub fn zip_all(dest: Option<&str>) -> anyhow::Result<String> {
    use std::io::Write as _;
    use zip::write::SimpleFileOptions;

    let items = list();
    if items.is_empty() {
        anyhow::bail!("文件托盘是空的");
    }
    let dest = match dest {
        Some(d) => PathBuf::from(d),
        None => {
            let stamp = now_ms();
            std::env::temp_dir().join(format!("desop-shelf-{stamp}.zip"))
        }
    };
    let file = std::fs::File::create(&dest)?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut used: Vec<String> = Vec::new();

    for item in &items {
        let src = Path::new(&item.path);
        if !src.is_file() {
            continue;
        }
        let mut name = item.name.clone();
        let mut n = 1;
        while used.contains(&name) {
            let p = Path::new(&item.name);
            let stem = p
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| item.name.clone());
            let ext = p
                .extension()
                .map(|s| format!(".{}", s.to_string_lossy()))
                .unwrap_or_default();
            name = format!("{stem} ({n}){ext}");
            n += 1;
        }
        used.push(name.clone());
        zw.start_file(name, opts)?;
        let mut f = std::fs::File::open(src)?;
        std::io::copy(&mut f, &mut zw)?;
        zw.flush().ok();
    }
    zw.finish()?;
    Ok(dest.to_string_lossy().to_string())
}

// ── 命令 ────────────────────────────────────────────────────────────────

#[tauri::command]
pub fn part_shelf_add(paths: Vec<String>) -> Result<String, String> {
    let list = add(&paths);
    serde_json::to_string(&list).map_err(|e| format!("序列化文件托盘失败：{e}"))
}

#[tauri::command]
pub fn part_shelf_list() -> Result<String, String> {
    serde_json::to_string(&list()).map_err(|e| format!("序列化文件托盘失败：{e}"))
}

#[tauri::command]
pub fn part_shelf_remove(path: String) -> Result<String, String> {
    serde_json::to_string(&remove(&path)).map_err(|e| format!("序列化文件托盘失败：{e}"))
}

#[tauri::command]
pub fn part_shelf_clear() -> Result<String, String> {
    let _ = size_cache_limit();
    clear();
    serde_json::to_string(&Vec::<ShelfItem>::new()).map_err(|e| format!("序列化文件托盘失败：{e}"))
}

/// 打包并返回 zip 路径。
#[tauri::command]
pub fn part_shelf_zip(dest: Option<String>) -> Result<String, String> {
    zip_all(dest.as_deref()).map_err(|e| format!("打包失败：{e}"))
}

/// 批量「拖出」的替代路径：写进剪贴板，用户可在资源管理器直接粘贴。
#[tauri::command]
pub fn part_shelf_copy(paths: Option<Vec<String>>) -> Result<usize, String> {
    let targets: Vec<PathBuf> = match paths {
        Some(p) => p.into_iter().map(PathBuf::from).collect(),
        None => list().into_iter().map(|i| PathBuf::from(i.path)).collect(),
    };
    if targets.is_empty() {
        return Err("文件托盘是空的".into());
    }
    crate::platform::clipboard()
        .copy_files(&targets)
        .map_err(|e| format!("写入剪贴板失败：{e}"))?;
    Ok(targets.len())
}

/// 在资源管理器里选中这些文件（批量拖出的第二条路）。
#[tauri::command]
pub fn part_shelf_reveal(path: Option<String>) -> Result<(), String> {
    let target = match path {
        Some(p) => PathBuf::from(p),
        None => {
            let items = list();
            items
                .first()
                .map(|i| PathBuf::from(&i.path))
                .ok_or_else(|| "文件托盘是空的".to_string())?
        }
    };
    crate::platform::launcher()
        .launch(
            Path::new("explorer.exe"),
            Some(&format!("/select,\"{}\"", target.display())),
            None,
        )
        .map_err(|e| format!("打开资源管理器失败：{e}"))
}

fn size_cache_limit() -> usize {
    SIZE_CACHE_LIMIT
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 文件托盘是全局静态，测试并行会互相污染 → 串行化。
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn lock() -> parking_lot::MutexGuard<'static, ()> {
        TEST_LOCK.lock()
    }

    #[test]
    fn add_skips_missing_paths() {
        let _g = lock();
        clear();
        let added = add(&[r"C:\definitely\not\here.bin".into()]);
        assert!(added.is_empty());
    }

    #[test]
    fn add_dedups_and_clear_empties() {
        let _g = lock();
        clear();
        let exe = std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let added = add(&[exe.clone(), exe.clone()]);
        assert_eq!(added.len(), 1);
        assert!(added[0].size > 0);
        clear();
        assert!(list().is_empty());
    }

    #[test]
    fn zip_refuses_empty_shelf() {
        let _g = lock();
        clear();
        assert!(zip_all(None).is_err());
    }

    #[test]
    fn remove_takes_one_out() {
        let _g = lock();
        clear();
        let exe = std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .to_string();
        add(std::slice::from_ref(&exe));
        let after = remove(&exe);
        assert!(after.is_empty());
    }
}
