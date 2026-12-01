# 打包

两种交付物、一套配置。改版本只改 `VERSION`，然后 `cargo run -p xtask -- sync-version`。

## 前置

- Windows 10 1803+（`tar`/`curl`/`powershell` 都在系统里）
- Rust stable + Node 20 + pnpm 9
- `cargo install tauri-cli --version "^2"`

## 安装包（T-M7-02）

```powershell
# 1. 先构建守护进程 sidecar，按 target-triple 命名
cargo build --release --bin desop-watchdog
Copy-Item target\release\desop-watchdog.exe binaries\desop-watchdog-x86_64-pc-windows-msvc.exe -Force

# 2. 校验打包配置
cargo run -q -p xtask -- package --check

# 3. 出包
cargo tauri build --bundles nsis
```

产物：`target\release\bundle\nsis\Desop_<ver>_x64-setup.exe`

配置要点（`tauri.conf.json` → `bundle`）：

| 项 | 值 | 为什么 |
|---|---|---|
| `windows.nsis.installMode` | `currentUser` | 免管理员，装到 `%LOCALAPPDATA%` |
| `windows.nsis.languages` | `SimpChinese`, `English` | T-M7-08 双语 |
| `windows.nsis.displayLanguageSelector` | `true` | 让用户选安装语言 |
| `windows.webviewInstallMode` | `downloadBootstrapper` | 不把 80MB 的 WebView2 塞进安装包 |
| `externalBin` | `binaries/desop-watchdog` | 守护进程必须和主 exe 同目录 |

> `binaries/` 里的产物不入库（见 `.gitignore`）。本地没有 sidecar 时 `build.rs` 会临时把
> `bundle.externalBin` 置空，所以日常 `cargo test` 不会被它挡住。
> **副作用**：本地 `cargo tauri build` 若没先放好 sidecar，打出来的包不含 watchdog。

## 绿色版（T-M7-01）

```powershell
cargo build --release
cargo run -q -p xtask -- package --green
```

产物：`dist\Desop-<ver>-portable\` 与 `dist\Desop-<ver>-portable.zip`

目录内容：

```text
Desop-0.0.1-portable/
├─ desop.exe               主程序（单文件即可运行）
├─ desop-watchdog.exe      守护进程（可删，删了不自动恢复）
├─ desop-portable.txt      便携标记 → 配置写 data\
├─ README.txt              一句话说明
├─ LICENSE / LICENSE-MIT
└─ data/                   首次运行时创建
```

「单体 exe」的含义是：**只有 desop.exe 也能完整跑**，watchdog 是可选增强。
WebView2 由系统提供（Win11 自带，Win10 需装一次）。

## CI

`.github/workflows/release.yml`：推 `v*` tag 触发，windows-latest 上

1. 构建 watchdog → 复制成 triple 命名；
2. 跑 `xtask gate` + `xtask package --check`；
3. `tauri-action` 出 NSIS 并建 Release（draft）；
4. `xtask package --green` 出 zip 并附加到同一个 Release。

## 验收清单（对应任务卡）

- [ ] `xtask package --check` 输出 OK
- [ ] NSIS 安装后不弹 UAC，装到 `%LOCALAPPDATA%\Desop`
- [ ] 安装语言可选中文/英文
- [ ] 绿色 zip 解压到中文路径可运行，配置写在 `data\`
- [ ] 安装版卸载后 `reg query HKCU\Software\Desop` 为空
- [ ] `desop-watchdog.exe` 与主 exe 同目录，任务管理器强杀主进程 3 秒内恢复
- [ ] 托盘「退出」后 10 秒内没有被拉起
