//! 配置快照（T-M6-07）。
//!
//! 一套快照 = 完整 `AppConfig` 的副本（主题、Dock、菜单栏、小组件、灵动岛、壁纸全在里面）。
//! 存两个用途：
//! 1. 「工作 / 游戏」两套布局一键切换；
//! 2. 导出成文件给人分享或备份。
//!
//! 存储位置 `<config_dir>/profiles.json`，与 `config.json` 分开——
//! 主配置坏了还能用快照恢复，这是 R-DES「可恢复」的一部分。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::app::config::AppConfig;

pub const MAX_PROFILES: usize = 32;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    /// 保存时刻（Unix 秒），用于界面排序与「覆盖」提示
    pub saved_at: u64,
    pub config: AppConfig,
    /// §6.13.3：主题独立落 `theme.json`，快照必须一并带上，否则切布局不换色
    #[serde(default)]
    pub theme: crate::app::theme::ThemeConfig,
}

/// 列表项：不带 config，避免把几十 KB 配置推给前端。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMeta {
    pub name: String,
    pub saved_at: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct ProfileFile {
    profiles: Vec<Profile>,
}

fn path_of(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("找不到配置目录：{e}"))?;
    Ok(dir.join("profiles.json"))
}

fn load_file(app: &tauri::AppHandle) -> ProfileFile {
    let Ok(p) = path_of(app) else {
        return ProfileFile::default();
    };
    std::fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_file(app: &tauri::AppHandle, file: &ProfileFile) -> Result<(), String> {
    let p = path_of(app)?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建配置目录失败：{e}"))?;
    }
    // 原子写：临时文件 + rename（R-DES-09）
    let tmp = p.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(file).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| format!("写入快照失败：{e}"))?;
    std::fs::rename(&tmp, &p).map_err(|e| format!("替换快照失败：{e}"))?;
    Ok(())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn list(app: &tauri::AppHandle) -> Vec<ProfileMeta> {
    let mut out: Vec<ProfileMeta> = load_file(app)
        .profiles
        .into_iter()
        .map(|p| ProfileMeta {
            name: p.name,
            saved_at: p.saved_at,
        })
        .collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.saved_at));
    out
}

/// 保存当前配置为 `name`；同名覆盖。
pub fn save(app: &tauri::AppHandle, name: &str) -> Result<ProfileMeta, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("快照名不能为空".into());
    }
    if name.chars().count() > 40 {
        return Err("快照名最长 40 字".into());
    }
    let mut file = load_file(app);
    let profile = Profile {
        name: name.to_string(),
        saved_at: now_secs(),
        config: crate::app::config::load(app),
        theme: crate::app::theme::load(app),
    };
    match file.profiles.iter_mut().find(|p| p.name == name) {
        Some(slot) => *slot = profile,
        None => {
            if file.profiles.len() >= MAX_PROFILES {
                return Err(format!("最多 {MAX_PROFILES} 套快照，请先删一套"));
            }
            file.profiles.push(profile);
        }
    }
    save_file(app, &file)?;
    Ok(ProfileMeta {
        name: name.to_string(),
        saved_at: now_secs(),
    })
}

/// 应用快照：整份配置覆盖 + 各部件广播刷新。
pub fn apply(app: &tauri::AppHandle, name: &str) -> Result<AppConfig, String> {
    let file = load_file(app);
    let p = file
        .profiles
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("没有名为「{name}」的快照"))?;
    let mut cfg = p.config;
    cfg.version = crate::app::config::CONFIG_VERSION;
    crate::app::config::save(app, &cfg).map_err(|e| format!("写入配置失败：{e}"))?;
    // 主题走 theme::apply（自己落盘 + 广播），失败不回滚配置——配置已经生效，
    // 主题坏了下一次 theme_set 还能修，回滚反而让用户看到「点了没反应」。
    crate::app::theme::apply(app, p.theme)
        .map_err(|e| format!("配置已应用，但主题写入失败：{e}"))?;
    broadcast_reload(app);
    Ok(cfg)
}

pub fn delete(app: &tauri::AppHandle, name: &str) -> Result<(), String> {
    let mut file = load_file(app);
    let before = file.profiles.len();
    file.profiles.retain(|p| p.name != name);
    if file.profiles.len() == before {
        return Err(format!("没有名为「{name}」的快照"));
    }
    save_file(app, &file)
}

pub fn export(app: &tauri::AppHandle, name: &str, dest: &str) -> Result<(), String> {
    let file = load_file(app);
    let p = file
        .profiles
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("没有名为「{name}」的快照"))?;
    let body = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
    std::fs::write(dest, body).map_err(|e| format!("写文件失败：{e}"))
}

/// 导出到「下载」目录，返回落盘路径（没有保存对话框时用它）。
pub fn export_auto(app: &tauri::AppHandle, name: &str) -> Result<String, String> {
    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_config_dir())
        .map_err(|e| format!("找不到下载目录：{e}"))?;
    let safe: String = name
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
        .collect();
    let dest = dir.join(format!("Desop-快照-{safe}.json"));
    export(app, name, &dest.to_string_lossy())?;
    Ok(dest.to_string_lossy().to_string())
}

/// 导入：接受「单套 Profile」或「多套 ProfileFile」两种格式。
pub fn import(app: &tauri::AppHandle, src: &str) -> Result<Vec<ProfileMeta>, String> {
    let body = std::fs::read_to_string(src).map_err(|e| format!("读文件失败：{e}"))?;
    let incoming: Vec<Profile> = if let Ok(one) = serde_json::from_str::<Profile>(&body) {
        vec![one]
    } else if let Ok(many) = serde_json::from_str::<ProfileFile>(&body) {
        many.profiles
    } else {
        return Err("不是合法的快照文件".into());
    };
    if incoming.is_empty() {
        return Err("快照文件里没有内容".into());
    }
    let mut file = load_file(app);
    let mut out = Vec::new();
    for mut p in incoming {
        p.saved_at = now_secs();
        match file.profiles.iter_mut().find(|x| x.name == p.name) {
            Some(slot) => *slot = p.clone(),
            None => {
                if file.profiles.len() >= MAX_PROFILES {
                    return Err(format!("最多 {MAX_PROFILES} 套快照"));
                }
                file.profiles.push(p.clone());
            }
        }
        out.push(ProfileMeta {
            name: p.name,
            saved_at: p.saved_at,
        });
    }
    save_file(app, &file)?;
    Ok(out)
}

/// 应用快照后通知所有窗口：主题变了、配置也变了。
fn broadcast_reload(app: &tauri::AppHandle) {
    use tauri::Emitter;
    let _ = app.emit("config:reload", ());
    let _ = app.emit("wp:state", crate::wallpaper::build_state(app));
}

// ───────────────────────── 命令 ─────────────────────────

#[tauri::command]
pub fn profile_list(app: tauri::AppHandle) -> Vec<ProfileMeta> {
    list(&app)
}

#[tauri::command]
pub fn profile_save(app: tauri::AppHandle, name: String) -> Result<Vec<ProfileMeta>, String> {
    save(&app, &name)?;
    Ok(list(&app))
}

#[tauri::command]
pub fn profile_apply(app: tauri::AppHandle, name: String) -> Result<Vec<ProfileMeta>, String> {
    apply(&app, &name)?;
    Ok(list(&app))
}

#[tauri::command]
pub fn profile_delete(app: tauri::AppHandle, name: String) -> Result<Vec<ProfileMeta>, String> {
    delete(&app, &name)?;
    Ok(list(&app))
}

#[tauri::command]
pub fn profile_export(app: tauri::AppHandle, name: String, dest: String) -> Result<(), String> {
    export(&app, &name, &dest)
}

#[tauri::command]
pub fn profile_export_auto(app: tauri::AppHandle, name: String) -> Result<String, String> {
    export_auto(&app, &name)
}

#[tauri::command]
pub fn profile_import(app: tauri::AppHandle, src: String) -> Result<Vec<ProfileMeta>, String> {
    import(&app, &src)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_meta_serializes_camel_case() {
        let m = ProfileMeta {
            name: "工作".into(),
            saved_at: 42,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("savedAt"), "前端按 camelCase 读：{json}");
        let back: ProfileMeta = serde_json::from_str(&json).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn importing_a_single_profile_shape_is_accepted() {
        // 导出的是「单套 Profile」，导入要能吃回来
        let p = Profile {
            name: "游戏".into(),
            saved_at: 1,
            config: AppConfig::default(),
            theme: crate::app::theme::ThemeConfig::default(),
        };
        let body = serde_json::to_string(&p).unwrap();
        assert!(serde_json::from_str::<Profile>(&body).is_ok());
    }

    #[test]
    fn profile_file_roundtrips() {
        let f = ProfileFile {
            profiles: vec![Profile {
                name: "工作".into(),
                saved_at: 9,
                config: AppConfig::default(),
                theme: crate::app::theme::ThemeConfig::default(),
            }],
        };
        let body = serde_json::to_string(&f).unwrap();
        let back: ProfileFile = serde_json::from_str(&body).unwrap();
        assert_eq!(back, f);
    }
}
