//! 菜单栏插件清单（§6.3.2–6.3.4 / T-M3-08 扩展）。
//!
//! 状态栏 = **三个固定项**（时钟、控制中心、托盘折叠）+ **内置插件** + **第三方插件**。
//! 第三方插件的接口就是一个目录：
//!
//! ```text
//! <data>/plugins/menubar/<plugin-id>/
//!   manifest.json   必需
//!   icon.png        可选（16×16，缺省用文字首字）
//!   <可执行文件>      process 型必需
//! ```
//!
//! 本模块只做**清单层**：扫描、校验、排序、落盘启停状态。
//! 取值（跑进程 / 读内置指标）在 `menubar.rs` 与前端。
//!
//! 设计取舍（§6.3.3 的沙箱约束）：
//! - **不读任意文件**：process 型插件的工作目录被钉在自己目录，
//!   参数为空，stdin 关闭，只取 stdout；这是契约层约束，不是内核级隔离
//!   （AppContainer 见 `TODO.md`）。
//! - **不能直接画**：输出一律当纯文本，前端按 `width` 裁剪，不进 HTML。
//! - **不联网**：不提供任何网络 API，插件想联网只能靠自己的进程——
//!   而进程没有网络权限这一条我们无法在用户态强制，同样记在 TODO。
//! - **200ms 刷新超时**：超时保留上一次的值，不显示错误闪烁。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// 单次取值的墙钟上限（§6.3.3）。
pub const REFRESH_TIMEOUT_MS: u64 = 200;
/// `refreshMs` 下限（§6.3.2）：比这更快没有意义，只会烧 CPU。
pub const MIN_REFRESH_MS: u64 = 500;
/// 插件宽度范围（§6.3.2）。
pub const MIN_WIDTH: u32 = 16;
pub const MAX_WIDTH: u32 = 240;
/// 连续失败多少次后自动禁用（§6.3.4）。
pub const MAX_CONSECUTIVE_FAILURES: u32 = 3;

/// 内置插件的名字（`source.type = "builtin"` 时 `source.name` 只能取这些）。
pub const BUILTIN_NAMES: [&str; 9] = [
    "battery",
    "volume",
    "network",
    "ime",
    "cpu",
    "memory",
    "disk",
    "bluetooth",
    "dnd",
];

/// 三个固定项（不可关闭、不在清单里）。
pub const FIXED_ITEMS: [&str; 3] = ["clock", "control-center", "tray-fold"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Source {
    /// 内置指标，`name` ∈ [`BUILTIN_NAMES`]
    Builtin { name: String },
    /// 外部进程，`name` 是插件目录里的可执行文件名
    Process { name: String },
}

impl Source {
    pub fn name(&self) -> &str {
        match self {
            Source::Builtin { name } | Source::Process { name } => name,
        }
    }
}

/// 点击行为。`none` / `open:<url>` / `exec:<命令>`（§6.3.2）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    None,
    Open(String),
    Exec(String),
}

impl Click {
    pub fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        if s.is_empty() || s.eq_ignore_ascii_case("none") {
            return Ok(Click::None);
        }
        if let Some(rest) = s.strip_prefix("open:") {
            let url = rest.trim();
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err(format!("open: 只接受 http/https 链接，收到「{url}」"));
            }
            return Ok(Click::Open(url.to_string()));
        }
        if let Some(rest) = s.strip_prefix("exec:") {
            let cmd = rest.trim();
            if cmd.is_empty() {
                return Err("exec: 后面不能为空".into());
            }
            return Ok(Click::Exec(cmd.to_string()));
        }
        Err(format!(
            "click 只接受 none / open:<url> / exec:<命令>，收到「{s}」"
        ))
    }

    pub fn as_str(&self) -> String {
        match self {
            Click::None => "none".into(),
            Click::Open(u) => format!("open:{u}"),
            Click::Exec(c) => format!("exec:{c}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub refresh_ms: u64,
    pub width: u32,
    pub source: Source,
    /// 原始串，校验时用 [`Click::parse`] 解释
    #[serde(default)]
    pub click: Option<String>,
}

impl Manifest {
    /// 清单校验（§6.3.2 的字段约束）。返回第一条错误，够给用户看了。
    pub fn validate(&self) -> Result<(), String> {
        if self.id.is_empty() || self.id.len() > 64 {
            return Err("id 必须非空且不超过 64 字符".into());
        }
        if !self
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(format!("id「{}」只能用 a-z、0-9 和连字符", self.id));
        }
        if self.name.trim().is_empty() || self.name.chars().count() > 32 {
            return Err("name 必须非空且不超过 32 字".into());
        }
        if self.refresh_ms < MIN_REFRESH_MS {
            return Err(format!(
                "refreshMs 不能小于 {MIN_REFRESH_MS}（收到 {}）",
                self.refresh_ms
            ));
        }
        if !(MIN_WIDTH..=MAX_WIDTH).contains(&self.width) {
            return Err(format!(
                "width 必须在 {MIN_WIDTH}–{MAX_WIDTH} 之间（收到 {}）",
                self.width
            ));
        }
        match &self.source {
            Source::Builtin { name } => {
                if !BUILTIN_NAMES.contains(&name.as_str()) {
                    return Err(format!(
                        "builtin 只支持 {}，收到「{name}」",
                        BUILTIN_NAMES.join(" / ")
                    ));
                }
            }
            Source::Process { name } => {
                if name.trim().is_empty() {
                    return Err("process 型必须给出可执行文件名".into());
                }
                // 只能是插件目录里的文件：不许穿越、不许绝对路径
                if name.contains("..") || name.contains('/') || name.contains('\\') {
                    return Err(format!("可执行文件名不能带路径：「{name}」"));
                }
            }
        }
        if let Some(c) = &self.click {
            Click::parse(c)?;
        }
        Ok(())
    }

    pub fn click_action(&self) -> Click {
        self.click
            .as_deref()
            .and_then(|c| Click::parse(c).ok())
            .unwrap_or(Click::None)
    }
}

/// 清单坏掉的插件：保留目录与原因，前端要**显示路径**让用户自己去修（§6.3.4）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Broken {
    pub dir: String,
    pub reason: String,
}

/// 一个可用的插件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Loaded {
    pub dir: String,
    pub manifest: Manifest,
    /// 有没有 icon.png
    pub has_icon: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub loaded: Vec<Loaded>,
    pub broken: Vec<Broken>,
}

/// 扫描 `<root>/<plugin-id>/manifest.json`。
///
/// 排序规则：按 id 字典序——插件之间没有「顺序」概念，
/// 让用户在菜单栏里拖动排序只会和 `status_items` 打架，不如固定。
pub fn scan_root(root: &Path) -> Scan {
    let mut out = Scan::default();
    let Ok(entries) = std::fs::read_dir(root) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let manifest_path = dir.join("manifest.json");
        let dir_s = dir.display().to_string();
        let body = match std::fs::read_to_string(&manifest_path) {
            Ok(b) => b,
            Err(e) => {
                out.broken.push(Broken {
                    dir: dir_s,
                    reason: format!("读不到 manifest.json：{e}"),
                });
                continue;
            }
        };
        let manifest: Manifest = match serde_json::from_str(&body) {
            Ok(m) => m,
            Err(e) => {
                out.broken.push(Broken {
                    dir: dir_s,
                    reason: format!("manifest.json 不是合法 JSON：{e}"),
                });
                continue;
            }
        };
        if let Err(e) = manifest.validate() {
            out.broken.push(Broken {
                dir: dir_s,
                reason: e,
            });
            continue;
        }
        // 目录名必须等于 id，否则启停状态会张冠李戴
        let folder = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        if folder != manifest.id {
            out.broken.push(Broken {
                dir: dir_s,
                reason: format!("目录名「{folder}」与 id「{}」不一致", manifest.id),
            });
            continue;
        }
        if let Source::Process { name } = &manifest.source {
            if !dir.join(name).is_file() {
                out.broken.push(Broken {
                    dir: dir_s,
                    reason: format!("找不到可执行文件「{name}」"),
                });
                continue;
            }
        }
        out.loaded.push(Loaded {
            has_icon: dir.join("icon.png").is_file(),
            dir: dir_s,
            manifest,
        });
    }
    out.loaded.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    out.broken.sort_by(|a, b| a.dir.cmp(&b.dir));
    out
}

/// 跑一次 process 型插件取值。
///
/// 契约（§6.3.3）：
/// - 工作目录 = 插件自己的目录；
/// - 不传参数、不给 stdin；
/// - stdout 首行当显示文本，超长截断到 64 字符；
/// - 超过 [`REFRESH_TIMEOUT_MS`] 杀掉进程并返回超时错误。
pub fn run_process(dir: &Path, exe: &str) -> Result<String, String> {
    run_process_timeout(dir, exe, REFRESH_TIMEOUT_MS)
}

/// 同 [`run_process`]，但超时可指定。生产只用 200ms；
/// 测试给长一点，避免并行跑测试时被 CPU 抢占误判超时。
fn run_process_timeout(dir: &Path, exe: &str, timeout_ms: u64) -> Result<String, String> {
    let mut child = std::process::Command::new(dir.join(exe))
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("启动失败：{e}"))?;

    let mut stdout = child.stdout.take().ok_or("拿不到 stdout")?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut buf = String::new();
        let _ = stdout.read_to_string(&mut buf);
        let _ = tx.send(buf);
    });

    match rx.recv_timeout(Duration::from_millis(timeout_ms)) {
        Ok(text) => {
            let _ = child.wait();
            let first = text.lines().next().unwrap_or("").trim().to_string();
            Ok(truncate_chars(&first, 64))
        }
        Err(_) => {
            // 超时：进程可能卡在 IO 上，杀掉，避免插件越积越多
            let _ = child.kill();
            let _ = child.wait();
            Err(format!("取值超时（>{timeout_ms}ms）"))
        }
    }
}

/// 按字符截断（不能按字节切，会切碎中文）。
pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// 插件启停状态，落 `<config>/menubar-plugins.json`。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PluginPrefs {
    /// 被用户关掉的插件 id
    pub disabled: Vec<String>,
}

impl PluginPrefs {
    pub fn is_enabled(&self, id: &str) -> bool {
        !self.disabled.iter().any(|x| x == id)
    }

    pub fn set(&mut self, id: &str, enabled: bool) {
        self.disabled.retain(|x| x != id);
        if !enabled {
            self.disabled.push(id.to_string());
        }
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)
    }
}

/// 插件根目录：`<data>/plugins/menubar`。
pub fn plugins_root(data_dir: &Path) -> PathBuf {
    data_dir.join("plugins").join("menubar")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("desop-mbp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn manifest_json(id: &str) -> String {
        format!(
            r#"{{"id":"{id}","name":"示例","refreshMs":1000,"width":40,
               "source":{{"type":"builtin","name":"cpu"}}}}"#
        )
    }

    #[test]
    fn valid_manifest_passes() {
        let m: Manifest = serde_json::from_str(&manifest_json("my-cpu")).unwrap();
        assert!(m.validate().is_ok());
        assert_eq!(m.source, Source::Builtin { name: "cpu".into() });
    }

    #[test]
    fn id_charset_is_enforced() {
        let mut m: Manifest = serde_json::from_str(&manifest_json("My_CPU")).unwrap();
        m.id = "My_CPU".into();
        assert!(m.validate().is_err(), "大写与下划线必须被拒");
        m.id = "ok-id-9".into();
        assert!(m.validate().is_ok());
    }

    #[test]
    fn refresh_interval_has_a_floor() {
        let mut m: Manifest = serde_json::from_str(&manifest_json("a")).unwrap();
        m.refresh_ms = 499;
        assert!(m.validate().is_err());
        m.refresh_ms = 500;
        assert!(m.validate().is_ok());
    }

    #[test]
    fn width_range_is_enforced() {
        let mut m: Manifest = serde_json::from_str(&manifest_json("a")).unwrap();
        m.width = 15;
        assert!(m.validate().is_err());
        m.width = 241;
        assert!(m.validate().is_err());
        m.width = 16;
        assert!(m.validate().is_ok());
        m.width = 240;
        assert!(m.validate().is_ok());
    }

    #[test]
    fn process_source_cannot_point_outside_its_dir() {
        let mut m: Manifest = serde_json::from_str(&manifest_json("a")).unwrap();
        m.source = Source::Process {
            name: "../evil.exe".into(),
        };
        assert!(m.validate().is_err());
        m.source = Source::Process {
            name: r"C:\Windows\System32\cmd.exe".into(),
        };
        assert!(m.validate().is_err());
        m.source = Source::Process {
            name: "plugin.exe".into(),
        };
        assert!(m.validate().is_ok());
    }

    #[test]
    fn builtin_names_are_whitelisted() {
        let mut m: Manifest = serde_json::from_str(&manifest_json("a")).unwrap();
        m.source = Source::Builtin {
            name: "not-a-thing".into(),
        };
        assert!(m.validate().is_err());
    }

    #[test]
    fn click_parsing_covers_all_three_forms() {
        assert_eq!(Click::parse("none").unwrap(), Click::None);
        assert_eq!(Click::parse("").unwrap(), Click::None);
        assert_eq!(
            Click::parse("open:https://example.com").unwrap(),
            Click::Open("https://example.com".into())
        );
        assert!(
            Click::parse("open:file:///etc/passwd").is_err(),
            "只许 http(s)"
        );
        assert_eq!(
            Click::parse("exec:calc.exe").unwrap(),
            Click::Exec("calc.exe".into())
        );
        assert!(Click::parse("exec:").is_err());
        assert!(Click::parse("rm -rf /").is_err(), "没有前缀必须被拒");
    }

    #[test]
    fn scan_finds_good_and_reports_broken_with_paths() {
        let root = tmp("scan");
        // 好的
        let good = root.join("good-one");
        std::fs::create_dir_all(&good).unwrap();
        std::fs::write(good.join("manifest.json"), manifest_json("good-one")).unwrap();
        // 清单坏掉的
        let bad = root.join("broken");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("manifest.json"), "{ not json").unwrap();
        // 目录名和 id 不一致
        let mismatch = root.join("dir-name");
        std::fs::create_dir_all(&mismatch).unwrap();
        std::fs::write(mismatch.join("manifest.json"), manifest_json("other-id")).unwrap();

        let scan = scan_root(&root);
        assert_eq!(scan.loaded.len(), 1);
        assert_eq!(scan.loaded[0].manifest.id, "good-one");
        assert_eq!(scan.broken.len(), 2);
        assert!(scan
            .broken
            .iter()
            .any(|b| b.reason.contains("不是合法 JSON")));
        assert!(scan.broken.iter().any(|b| b.reason.contains("不一致")));
        assert!(
            scan.broken.iter().all(|b| !b.dir.is_empty()),
            "坏插件必须带路径给用户看"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn scan_of_missing_root_is_empty_not_an_error() {
        let scan = scan_root(Path::new("/definitely/not/here/desop"));
        assert!(scan.loaded.is_empty() && scan.broken.is_empty());
    }

    #[test]
    fn process_型插件必须存在可执行文件() {
        let root = tmp("procexe");
        let dir = root.join("p1");
        std::fs::create_dir_all(&dir).unwrap();
        let body = r#"{"id":"p1","name":"P1","refreshMs":1000,"width":40,
                       "source":{"type":"process","name":"p1.sh"}}"#;
        std::fs::write(dir.join("manifest.json"), body).unwrap();
        let scan = scan_root(&root);
        assert_eq!(scan.loaded.len(), 0);
        assert!(scan.broken[0].reason.contains("找不到可执行文件"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn run_process_reads_first_line_and_truncates() {
        let dir = tmp("runp");
        let script = dir.join("hello.sh");
        std::fs::write(&script, "#!/bin/sh\necho 第一行\necho second\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut p = std::fs::metadata(&script).unwrap().permissions();
            p.set_mode(0o755);
            std::fs::set_permissions(&script, p).unwrap();
            // 超时给 5s：并行跑测试时会抢 CPU，不能拿 200ms 墙钟当断言
            assert_eq!(
                run_process_timeout(&dir, "hello.sh", 5000).unwrap(),
                "第一行"
            );
            // 卡住的插件必须被判定超时并杀掉
            let slow = dir.join("slow.sh");
            std::fs::write(&slow, "#!/bin/sh\nsleep 5\necho never\n").unwrap();
            let mut p = std::fs::metadata(&slow).unwrap().permissions();
            p.set_mode(0o755);
            std::fs::set_permissions(&slow, p).unwrap();
            let err = run_process_timeout(&dir, "slow.sh", 150).unwrap_err();
            assert!(err.contains("超时"), "收到：{err}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn truncate_counts_characters_not_bytes() {
        assert_eq!(truncate_chars("中文测试", 10), "中文测试");
        let t = truncate_chars("一二三四五", 3);
        assert_eq!(t.chars().count(), 3);
        assert!(t.ends_with('…'));
    }

    #[test]
    fn prefs_roundtrip_and_toggle() {
        let dir = tmp("prefs");
        let path = dir.join("menubar-plugins.json");
        let mut p = PluginPrefs::default();
        assert!(p.is_enabled("a"));
        p.set("a", false);
        assert!(!p.is_enabled("a"));
        p.save(&path).unwrap();
        let back = PluginPrefs::load(&path);
        assert!(!back.is_enabled("a"));
        assert!(back.is_enabled("b"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn fixed_items_are_exactly_three() {
        assert_eq!(FIXED_ITEMS.len(), 3);
        const {
            assert!(BUILTIN_NAMES.len() == 9);
        }
    }
}
