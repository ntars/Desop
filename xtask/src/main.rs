//! xtask：项目门禁与版本单一源维护（R-DES-02 / 0A.6）。
//!
//! 用法：
//!   cargo run -p xtask -- gate
//!   cargo run -p xtask -- sync-version [--check]
//!   cargo run -p xtask -- acceptance [--verify|--seal]
//!   cargo run -p xtask -- check-unsafe
//!   cargo run -p xtask -- package [--check|--green]

use std::path::{Path, PathBuf};
use std::process::{exit, Command};

use anyhow::{bail, Context, Result};

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    let flags: Vec<String> = std::env::args().skip(2).collect();
    let has = |f: &str| flags.iter().any(|x| x == f);

    let r = match cmd.as_str() {
        "gate" => gate(),
        "sync-version" => sync_version(has("--check")),
        "acceptance" => acceptance(&flags),
        "check-unsafe" => check_unsafe(),
        "package" => package(&flags),
        _ => {
            eprintln!("usage: xtask <gate|sync-version|acceptance|check-unsafe|package>");
            exit(2);
        }
    };

    if let Err(e) = r {
        eprintln!("\n{e:#}");
        exit(1);
    }
}

fn root() -> Result<PathBuf> {
    // xtask 从仓库根或 xtask/ 下运行都成立：以含 VERSION 的目录为根。
    let cwd = std::env::current_dir()?;
    for dir in [cwd.clone(), cwd.join("..")] {
        if dir.join("VERSION").is_file() {
            return Ok(dir.canonicalize()?);
        }
    }
    bail!("找不到仓库根（缺少 VERSION）")
}

fn step(name: &str, f: impl FnOnce() -> Result<()>) -> usize {
    print!("[{name}] ");
    match f() {
        Ok(()) => {
            println!("PASS");
            0
        }
        Err(e) => {
            println!("FAIL: {e:#}");
            1
        }
    }
}

fn gate() -> Result<()> {
    let mut fail = 0;
    fail += step("fmt", || run("cargo", &["fmt", "--all", "--", "--check"]));
    fail += step("clippy", || {
        run(
            "cargo",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
        )
    });
    fail += step("test", || run("cargo", &["test", "--workspace", "--quiet"]));
    fail += step("version", || sync_version(true));
    fail += step("acceptance", || acceptance(&[]));
    fail += step("unsafe", check_unsafe);
    if fail > 0 {
        bail!("{fail} 项失败");
    }
    println!("\ngate: ALL PASS");
    Ok(())
}

fn run(bin: &str, args: &[&str]) -> Result<()> {
    let o = Command::new(bin)
        .args(args)
        .output()
        .with_context(|| format!("无法执行 {bin}"))?;
    if !o.status.success() {
        let out = String::from_utf8_lossy(&o.stdout);
        let err = String::from_utf8_lossy(&o.stderr);
        let tail: String = format!("{out}{err}")
            .lines()
            .rev()
            .take(25)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        bail!(
            "`{bin} {}` 退出 {:?}\n{tail}",
            args.join(" "),
            o.status.code()
        );
    }
    Ok(())
}

fn read_version(root: &Path) -> Result<String> {
    let raw = std::fs::read_to_string(root.join("VERSION"))?;
    let v = raw.trim().to_string();
    if v.is_empty() {
        bail!("VERSION 为空");
    }
    Ok(v)
}

/// TOML：定位 `section` 之后第一个 `version = "..."`。
fn replace_version_toml(text: &str, section: &str, new_ver: &str) -> Option<String> {
    let at = text.find(section)?;
    let rest = &text[at..];
    let key = "version = \"";
    let kpos = rest.find(key)?;
    let vstart = kpos + key.len();
    let vend = rest[vstart..].find('"')? + vstart;
    Some(join3(&text[..at], &rest[..vstart], &rest[vend..], new_ver))
}

/// JSON：定位 `"key"` 之后第一个 `"version": "..."`。
fn replace_version_json(text: &str, anchor: &str, new_ver: &str) -> Option<String> {
    let at = text.find(anchor)?;
    let rest = &text[at..];
    let vpos = rest.find("\"version\"")?;
    let after = &rest[vpos..];
    let colon = after.find(':')?;
    let quote_start = after[colon..].find('"')? + colon + 1;
    let quote_end = after[quote_start..].find('"')? + quote_start;

    let mut out = String::with_capacity(text.len() + 8);
    out.push_str(&text[..at]);
    out.push_str(&rest[..vpos]); // 锚点 -> "version" 之间的内容不能丢
    out.push_str(&after[..quote_start]);
    out.push_str(new_ver);
    out.push_str(&after[quote_end..]);
    Some(out)
}

fn join3(head: &str, mid: &str, tail: &str, ver: &str) -> String {
    let mut out = String::with_capacity(head.len() + mid.len() + tail.len() + 8);
    out.push_str(head);
    out.push_str(mid);
    out.push_str(ver);
    out.push_str(tail);
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fmt {
    Toml,
    Json,
}

struct VerTarget {
    path: &'static str,
    anchor: &'static str,
    fmt: Fmt,
}

const VERSION_TARGETS: &[VerTarget] = &[
    VerTarget {
        path: "Cargo.toml",
        anchor: "[package]",
        fmt: Fmt::Toml,
    },
    VerTarget {
        path: "tauri.conf.json",
        anchor: "\"productName\"",
        fmt: Fmt::Json,
    },
    VerTarget {
        path: "ui/package.json",
        anchor: "\"private\"",
        fmt: Fmt::Json,
    },
];

fn sync_version(check: bool) -> Result<()> {
    let root = root()?;
    let ver = read_version(&root)?;
    println!("VERSION = {ver}");

    let mut mismatch = Vec::new();
    for t in VERSION_TARGETS {
        let path = root.join(t.path);
        if !path.is_file() {
            mismatch.push(format!("{} 不存在", t.path));
            continue;
        }
        let text = std::fs::read_to_string(&path)?;
        let updated = match t.fmt {
            Fmt::Toml => replace_version_toml(&text, t.anchor, &ver),
            Fmt::Json => replace_version_json(&text, t.anchor, &ver),
        }
        .with_context(|| format!("{} 中找不到 version 字段", t.path))?;

        // JSON 目标顺便校验仍是合法 JSON（防止写坏配置文件）。
        if t.fmt == Fmt::Json {
            serde_json::from_str::<serde_json::Value>(&updated)
                .with_context(|| format!("{} 不是合法 JSON", t.path))?;
        }

        if updated == text {
            println!("  {} OK", t.path);
        } else {
            mismatch.push(format!("{} 版本不是 {ver}", t.path));
            if !check {
                std::fs::write(&path, &updated)?;
                println!("  {} 已同步为 {ver}", t.path);
            }
        }
    }

    if check && !mismatch.is_empty() {
        bail!("版本不一致：{}", mismatch.join("；"));
    }
    if !check && mismatch.is_empty() {
        println!("全部已同步");
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path)?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Ok(hex::encode(h.finalize()))
}

/// 0A.6：验收脚本与关键测试文件的哈希台账。
/// 台账文件格式：每行 `<sha256>  <相对路径>`。
const LEDGER: &str = "ACCEPTANCE.sha256";

fn acceptance_targets(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let scan = |dir: &Path, out: &mut Vec<String>| {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_file() {
                    if let Ok(rel) = p.strip_prefix(root) {
                        out.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
    };
    scan(&root.join("scripts/acceptance"), &mut out);
    if root.join("tests").is_dir() {
        scan(&root.join("tests"), &mut out);
    }
    out.sort();
    out
}

fn acceptance(flags: &[String]) -> Result<()> {
    let root = root()?;
    let ledger = root.join(LEDGER);

    if flags.iter().any(|f| f == "--seal") {
        // 手册 0A.6：封存需人工确认，模型不许自行封存。
        bail!("--seal 需人工确认后执行（模型不得自行封存）");
    }

    if !ledger.is_file() {
        let pending = acceptance_targets(&root);
        println!(
            "SKIP: 尚无 {LEDGER}（需人工 --seal）；待封存 {} 个文件",
            pending.len()
        );
        return Ok(());
    }

    let raw = std::fs::read_to_string(&ledger)?;
    let mut bad = Vec::new();
    let mut n = 0usize;
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.split_whitespace();
        let (Some(hash), Some(rel)) = (it.next(), it.next()) else {
            continue;
        };
        n += 1;
        let p = root.join(rel);
        if !p.is_file() {
            bad.push(format!("{rel} 缺失"));
            continue;
        }
        if sha256_file(&p)? != hash {
            bad.push(format!("{rel} 哈希不符"));
        }
    }
    if bad.is_empty() {
        println!("OK: {n} 个文件哈希一致");
        Ok(())
    } else {
        bail!("验收台账不通过：{}", bad.join("；"))
    }
}

/// R-DES-03 / R-DES-04：platform/ 外不许直接引用 windows crate。
fn check_unsafe() -> Result<()> {
    let root = root()?;
    let hits = walk_rs(&root.join("src"))?
        .into_iter()
        .filter(|p| !p.to_string_lossy().contains("/platform/"))
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?;
            let found: Vec<String> = text
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains("windows::Win32") || l.contains("windows_sys::Win32"))
                .map(|(i, l)| format!("{}:{}: {}", p.display(), i + 1, l.trim()))
                .collect();
            if found.is_empty() {
                None
            } else {
                Some(found.join("\n"))
            }
        })
        .collect::<Vec<_>>();

    if hits.is_empty() {
        Ok(())
    } else {
        bail!("platform/ 外出现 Win32 直接调用：\n{}", hits.join("\n"))
    }
}

fn walk_rs(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            out.extend(walk_rs(&p)?);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
    Ok(out)
}

// ───────────── 打包（T-M7-01 / T-M7-02） ─────────────

/// 手册要的两条交付物：
/// - **绿色单 exe**：解压即用，配置写在 exe 旁边的 `data/`（`desop-portable.txt` 标记）；
/// - **NSIS 安装包**：当前用户安装、中英双语、无需管理员。
///
/// `--check` 只校验配置齐全（CI 与本地都能跑，不需要 Windows 产物）；
/// `--green` 真正组装目录并打 zip。
fn package(flags: &[String]) -> Result<()> {
    let root = root()?;
    let check = flags.iter().any(|f| f == "--check");
    let green = flags.iter().any(|f| f == "--green");

    if !green {
        return package_check(&root);
    }
    let _ = check;
    package_green(&root)
}

fn package_check(root: &Path) -> Result<()> {
    let mut problems: Vec<String> = Vec::new();

    let conf_text =
        std::fs::read_to_string(root.join("tauri.conf.json")).context("读不到 tauri.conf.json")?;
    let conf: serde_json::Value = serde_json::from_str(&conf_text)?;
    let b = &conf["bundle"];

    if b["active"] != serde_json::Value::Bool(true) {
        problems.push("bundle.active 不是 true".into());
    }
    let targets: Vec<String> = b["targets"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    if !targets.iter().any(|t| t == "nsis") {
        problems.push("bundle.targets 缺 nsis（T-M7-02 要安装包）".into());
    }
    for icon in b["icon"].as_array().cloned().unwrap_or_default() {
        let p = icon.as_str().unwrap_or_default();
        if !root.join(p).is_file() {
            problems.push(format!("图标缺失：{p}"));
        }
    }
    let nsis = &b["windows"]["nsis"];
    if nsis["installMode"].as_str() != Some("currentUser") {
        problems.push("nsis.installMode 应为 currentUser（免管理员）".into());
    }
    let langs: Vec<String> = nsis["languages"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    for want in ["SimpChinese", "English"] {
        if !langs.iter().any(|l| l == want) {
            problems.push(format!("nsis.languages 缺 {want}（T-M7-08 双语）"));
        }
    }
    if b["externalBin"]
        .as_array()
        .map(|a| a.is_empty())
        .unwrap_or(true)
    {
        problems.push("bundle.externalBin 缺 desop-watchdog（T-M7-04 守护进程要随包发布）".into());
    }
    if !root.join(".github/workflows/release.yml").is_file() {
        problems.push("缺 .github/workflows/release.yml（tag 触发自动出包）".into());
    }

    let ver = read_version(root)?;
    if conf["version"].as_str() != Some(ver.as_str()) {
        problems.push(format!(
            "tauri.conf.json 版本 {} ≠ VERSION {ver}",
            conf["version"].as_str().unwrap_or("?")
        ));
    }

    if problems.is_empty() {
        println!("package --check: OK（NSIS 当前用户安装 / 双语 / 守护 sidecar / 图标 / 版本）");
        Ok(())
    } else {
        bail!("打包配置有问题：\n  - {}", problems.join("\n  - "))
    }
}

fn package_green(root: &Path) -> Result<()> {
    let ver = read_version(root)?;
    let exe_name = if cfg!(windows) { "desop.exe" } else { "desop" };
    let src_exe = root.join("target").join("release").join(exe_name);
    if !src_exe.is_file() {
        bail!("找不到 {}（先跑 cargo build --release）", src_exe.display());
    }

    let out = root.join("dist").join(format!("Desop-{ver}-portable"));
    if out.exists() {
        std::fs::remove_dir_all(&out)?;
    }
    std::fs::create_dir_all(&out)?;
    std::fs::copy(&src_exe, out.join(exe_name))?;

    let wd_name = if cfg!(windows) {
        "desop-watchdog.exe"
    } else {
        "desop-watchdog"
    };
    let wd = root.join("target").join("release").join(wd_name);
    let mut has_wd = false;
    if wd.is_file() {
        std::fs::copy(&wd, out.join(wd_name))?;
        has_wd = true;
    }

    // 便携标记：有这个文件，配置就写在 data/ 而不是 %APPDATA%
    std::fs::write(out.join("desop-portable.txt"), "portable\n")?;
    std::fs::write(
        out.join("README.txt"),
        format!(
            "Desop {ver} 绿色版\n\
             \n\
             1. 双击 {exe_name} 运行，无需安装。\n\
             2. 配置、快照、图标缓存都在 data\\ 里，换机器拷整个文件夹即可。\n\
             3. {}",
            if has_wd {
                "desop-watchdog.exe 是崩溃自恢复进程，别删；删了也能用，只是不再自动拉起。"
            } else {
                "本包未包含守护进程 desop-watchdog，主程序崩溃后需手动重开。"
            }
        ),
    )?;
    for file in ["LICENSE", "THIRD-PARTY.md"] {
        let p = root.join(file);
        if p.is_file() {
            std::fs::copy(&p, out.join(file))?;
        }
    }

    let zip = root.join("dist").join(format!("Desop-{ver}-portable.zip"));
    if zip.exists() {
        std::fs::remove_file(&zip)?;
    }
    // bsdtar（Win10+ 自带）与 zip 二选一，mac/linux 一般有 zip
    let status = Command::new("tar")
        .args([
            "-a",
            "-c",
            "-f",
            &zip.to_string_lossy(),
            "-C",
            &root.join("dist").to_string_lossy(),
            &format!("Desop-{ver}-portable"),
        ])
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("绿色版已生成：{}", zip.display());
            Ok(())
        }
        _ => {
            println!(
                "已组装目录（zip 步骤跳过，没有可用的 tar/zip）：{}",
                out.display()
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_version_toml_works() {
        let t = "[package]\nname = \"desop\"\nversion = \"0.0.1\"\nedition = \"2021\"\n";
        let out = replace_version_toml(t, "[package]", "0.2.0").unwrap();
        assert!(out.contains("version = \"0.2.0\""));
        assert_eq!(
            out,
            replace_version_toml(&out, "[package]", "0.2.0").unwrap()
        );
    }

    #[test]
    fn replace_version_json_works() {
        let t = "{\n  \"productName\": \"Desop\",\n  \"version\": \"0.0.1\"\n}\n";
        let out = replace_version_json(t, "\"productName\"", "1.2.3").unwrap();
        assert!(out.contains("\"version\": \"1.2.3\""));
        serde_json::from_str::<serde_json::Value>(&out).unwrap();
    }

    #[test]
    fn missing_field_is_none() {
        assert!(replace_version_toml("[package]\nname = \"x\"\n", "[package]", "1.0.0").is_none());
    }
}
