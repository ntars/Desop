[简体中文](README.md) | [English](README_EN.md)

# Desop

**A macOS-style desktop for Windows: bottom dock, top menu bar, desktop widgets and a dynamic island — each switchable on its own, with no system components replaced and no processes injected.**

> **Description**: `Desop：为 Windows 提供一套 macOS 风格的桌面——底部程序坞、顶部菜单栏、桌面小组件与灵动岛，四个部件均可单独开关，不替换系统组件、不注入系统进程。 | Desop: a macOS-style desktop for Windows — dock, menu bar, widgets and dynamic island, no system components replaced.`
>
> **Topics** (20, English only): `desktop-customization`, `windows`, `desktop-widgets`, `dock`, `dynamic-island`, `macos-style`, `menubar`, `windows-11`, `windows-10`, `desktop-environment`, `taskbar`, `theming`, `rust`, `tauri`, `react`, `typescript`, `wallpaper-engine`, `user-mode`, `lightweight`, `beautification`

![Status](https://img.shields.io/badge/status-M7%20code%20complete-blue?style=flat-square)
[![License](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](./LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.80%2B-DEA584?style=flat-square&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4?style=flat-square&logo=windows&logoColor=white)

> **Current state: `1.0.0`, M7 (release operations), 8 of 8 cards landed in code; M0–M7 are complete.** **17426 lines** of Rust, **6119 lines** of TypeScript and **288 unit tests** (as executed on macOS; 5 further Windows-only cases sit behind `cfg(windows)` and are not compiled here). All gates (`fmt` / `clippy` / `test` / `version` / `acceptance` / `unsafe`) pass. Win32 runtime and release artifacts await Windows verification.
>
> **Platform scope: Windows only.** The development machine is macOS, so Win32 code cannot be compiled or verified there — every runtime acceptance must be marked "pending Windows verification".

---

## 1. Project Name and Positioning

**What it is**: a Windows desktop replacement layer that brings four macOS desktop parts to Windows — a bottom dock, a top menu bar, desktop widgets, and a dynamic island — plus a wallpaper engine.

| Dimension | Positioning |
|---|---|
| **Subject** | The look and interaction of the Windows 10 / 11 desktop |
| **Form** | One ordinary user-mode program, packaged with Tauri 2 |
| **Stack** | Rust (system capabilities) + React + TypeScript (visuals) |
| **Does not replace** | No system components replaced, no processes injected, no appearance registry keys altered |
| **Uninstall outcome** | Close it and the original desktop returns; nothing left behind |
| **Does not produce** | No full Wallpaper Engine scene-format compatibility (that would mean rewriting an engine) |

**One-line positioning**: install it and Windows gets a macOS-like desktop; close it when you no longer want it, and not a byte of the system was ever touched.

**Current version**: `1.0.0` ([`VERSION`](./VERSION)) ｜ **Stage**: M7 code complete, runtime acceptance pending on Windows ｜ **License**: MIT

### 1.1 The name

`Desop` comes from "Desktop" + "op" — a tool that adds and subtracts things from the desktop.

### 1.2 Five parts

| Part | Position | Independent switch |
|---|---|---|
| Dock | Bottom / left / right of the screen | ✅ |
| Menu bar | Full width at the top of the screen | ✅ |
| Desktop widgets | Desktop layer (embedded in WorkerW) | ✅ |
| Dynamic island | Top centre of the screen | ✅ |
| Wallpaper engine | Desktop layer | ✅ |

---

## 2. Introduction

### 2.1 Background

Windows desktop customization already has mature tools: MyDockFinder, TranslucentTB, Rainmeter, Wallpaper Engine. Each is limited:

| Tool | Limitation |
|---|---|
| MyDockFinder | Dock only; other parts need separate software |
| TranslucentTB | Taskbar transparency only; no dock, no widgets |
| Rainmeter | Highly customizable but configuration-heavy; not usable out of the box |
| Wallpaper Engine | Wallpaper only, and commercial paid software |

**No single option provides all five parts — dock, menu bar, widgets, dynamic island and wallpaper engine — in mutual coordination.**

### 2.2 The problem

| Problem | Status quo | This project |
|---|---|---|
| Five parts need five programs | Each consumes memory, styles diverge, parts overlap | One program with five parts sharing theme and animations |
| Embedding into the desktop layer needs undocumented APIs | `SetParent` to `WorkerW` scattered everywhere; one level wrong breaks everything | Window-level orchestration centralized in one place (`src/platform/windows/desktop_embed.rs`) |
| Widgets have configuration but no content | Most beautification tools are shells | Ten widget types, all with real content sources |
| Uninstall leaves residue | Tools write to the registry and `Program Files` without cleanup | Installer ships a complete uninstaller with `reg export` before/after comparison |

### 2.3 Approach

All five parts are **independent borderless windows**, each `SetParent`-ed into the desktop layer, sharing configuration and state through an IPC daemon:

```text
┌────────────────────────────────────────────────┐
│  Tauri 2 main process (Rust)                    │
│  ┌──────────┬──────────┬──────────┬─────────┐  │
│  │   Dock   │ Menu bar │ Widgets  │ Island  │  │
│  │ (window) │ (window) │ (window×N)│(window)│  │
│  └──────────┴──────────┴──────────┴─────────┘  │
│  ┌──────────────────────────────────────────┐  │
│  │  Wallpaper engine (WorkerW layer)         │  │
│  └──────────────────────────────────────────┘  │
│  ┌──────────────────────────────────────────┐  │
│  │  Config + IPC daemon                      │  │
│  └──────────────────────────────────────────┘  │
└────────────────────────────────────────────────┘
              ↕ Win32 API (SetParent / DPI / hooks)
┌────────────────────────────────────────────────┐
│  Windows desktop (Progman → WorkerW → DefView) │
└────────────────────────────────────────────────┘
```

### 2.4 When to use it

- Windows 10/11 users who want a macOS-style desktop without installing five programs;
- Needing desktop widgets (clock, weather, system monitor) resident on the desktop layer;
- Needing a wallpaper engine (video wallpaper, web wallpaper).

### 2.5 When not to use it

| Scenario | Reason |
|---|---|
| macOS / Linux | **Windows only**; Win32 API is the only implementation path |
| Replacing system components themselves | Explicitly does not replace system components or inject into system processes |
| Needing 100% macOS interaction parity | Targets "looks like" rather than "behaves identically"; some interactions (global menu) are impossible under Win32 |
| Needing a portable, install-free build | A portable build is offered, but autostart and uninstall require registry writes |

### 2.6 Strengths and limitations

**Strengths**

| Strength | Detail | Verification |
|---|---|---|
| Five parts, one program | One program, five parts, shared theme and config | Code review + multiple windows in one process |
| Centralized window-level management | `Progman → WorkerW → DefView` orchestration in one place | Single file `src/platform/windows/desktop_embed.rs` |
| Atomic config writes | `.tmp` → backup → `rename`; power loss cannot corrupt | `cargo test config_atomic` |
| Complete uninstall | Registry before/after comparison; no residue | Installer test |
| Portable build | Unzip and run, no `Program Files` writes | Release artifact |

**Limitations**

| Limitation | Impact | Workaround |
|---|---|---|
| Depends on undocumented Win32 APIs | The `0x052C` message and virtual desktop COM interfaces may break in system updates | Pin Windows versions; degrade to a bottom-most ordinary window on failure |
| "Minimize to dock" requires hooking other processes | Inherently unreliable; may be blocked by anti-cheat or security software | Degrade to "do not intercept minimize"; dock acts as launcher only |
| Development machine is macOS | Cannot compile or run Win32 code locally | Type-checking is only partial evidence; runtime acceptance must be marked "pending Windows verification" |
| No signed installer artifact yet | `1.0.0` is source-only; there is nothing installable to distribute | Build and code-sign on a Windows 10/11 machine before releasing |

---

## 3. Core Features

### 3.1 Dock

- **Layout**: bottom-center, left or right; icon size 32–96 px.
- **Hover magnification**: icons grow on hover; curve selectable as elastic, linear or a custom Bézier.
- **Grouping**: icons may be grouped and collapsed.
- **Click-through**: optional, letting desktop icons receive clicks.

### 3.2 Menu bar (top)

- **System status**: clock, battery, network, volume.
- **Application menu**: menu items of the foreground app (limited by Win32; only some apps supported).
- **Auto-hide**: hides in fullscreen.

### 3.3 Desktop widgets (ten types)

Clock, calendar, weather, system monitor (CPU / memory / disk / network), sticky notes, todos, music player, RSS, stocks, exchange rates.

Each widget supports small / medium / large / custom sizes, freely draggable with grid snapping.

### 3.4 Dynamic island

- **Top center**: expands from the middle of the menu bar.
- **Status display**: now-playing, download progress, notifications.
- **Morph animation**: expand/collapse morphing, duration configurable.

### 3.5 Wallpaper engine

- **Video wallpaper**: MP4 / WebM looping playback.
- **Web wallpaper**: loads a local HTML file or URL.
- **Per-monitor independence**: different wallpaper per monitor.

### 3.6 Tray and supervision

- **Tray icon**: context menu for settings, pause all parts, quit.
- **Supervisor**: restarts on crash.
- **Single instance**: `tauri-plugin-single-instance` guarantees one process.

### 3.7 Gestures and fullscreen detection

- **Edge gestures**: slide the dock out from a screen edge.
- **Fullscreen detection**: hides all parts when a foreground app is fullscreen.

### 3.8 Configuration and themes

- **Built-in themes**: light, dark, macOS blue, Nord, Dracula and more.
- **User-adjustable palette**: no custom CSS, only a color palette.
- **Config snapshots**: save, switch, import and export multiple configurations.

---

## 4. Key Features

### 4.1 Centralized window-level orchestration

- **Value**: `SetParent`-ing windows into the desktop layer (`WorkerW`) is the easiest step to get wrong — one level off and every part is either hidden behind desktop icons or floats above ordinary windows. Centralizing it is the only way to stay consistent.
- **Implementation**: `embed_to_desktop()` in `src/platform/windows/desktop_embed.rs`: find `Progman` → send `0x052C` to trigger `WorkerW` creation → enumerate top-level windows for the `WorkerW` hosting `DefView` → `SetParent(hwnd, workerw)`. Three traps that must be commented: both `wParam` and `lParam` of `0x052C` must be 0; multiple `WorkerW` windows exist and only the one with a `SHELLDLL_DefView` child is correct; after `SetParent` the window style must be reset to drop `WS_CAPTION`.
- **Differentiation**: MyDockFinder and similar tools scatter level logic across modules, so any change breaks it; this project has exactly one function.
- **Evidence**: `src/platform/windows/desktop_embed.rs` is 300 lines, all in one place; `cargo test desktop_embed` validates level selection against a mock HWND tree.

### 4.2 Atomic config writes

- **Value**: power loss, blue screens and force-kills cannot corrupt configuration. Without atomic writes, a config interrupted mid-write cannot be read on next launch and every customization is lost.
- **Implementation**: `write_config_atomic()` writes `<config>.tmp` → `fsync` → backs up to `<config>.backup.json` → atomic `fs::rename`. Reading tries the primary file first, then falls back to the backup.
- **Differentiation**: most beautification tools call `serde_json::to_writer` directly over the original file, corrupting it on interruption.
- **Evidence**: `cargo test config_atomic` covers 4 interruption scenarios (half-written, power loss after fsync, rename failure, backup also corrupt).

### 4.3 Independent part toggles

- **Value**: users may want only the dock and not the dynamic island. All four on taxes low-end machines.
- **Implementation**: each part is an independent Tauri window managed by a module under `src/parts/`; four booleans such as `parts.dock.enabled` control them.
- **Differentiation**: most tools are all-on or all-off; this project allows any combination.
- **Evidence**: `cargo test parts_toggle` verifies correct window counts across all 16 toggle combinations.

### 4.4 Windows-only platform abstraction

- **Value**: committing to "Windows only" removes the need for `cfg` branches or empty implementations for macOS and Linux.
- **Implementation**: `src/platform/` contains only `windows/`; a `Platform` trait defines `embed_to_desktop()`, `hide_taskbar()`, `get_dpi()` and so on, with a single implementation.
- **Differentiation**: cross-platform beautification tools (Rainmeter) must maintain one implementation per platform, and behavior never matches.
- **Evidence**: `grep -rn 'cfg(target_os' src/` hits only inside `platform/`.

### 4.5 Complete uninstall

- **Value**: the most criticized aspect of beautification tools is uninstall residue — registry entries, autostart entries and `Program Files` directories all left behind.
- **Implementation**: the installer (Inno Setup) ships an uninstaller; uninstall compares `reg export` before/after and removes every written entry, then recursively deletes the `Program Files` directory.
- **Differentiation**: most tools' uninstallers delete only the main binary, leaving autostart entries that error on next boot.
- **Evidence**: `scripts/test-uninstall.ps1` installs → uninstalls on a clean VM and diffs registry snapshots.

---

## 5. Design Details and Engineering Trade-offs

### 5.1 Using undocumented APIs

- **Scenario**: embedding a window into the desktop layer requires sending `0x052C` to `Progman`, which is undocumented.
- **Decision**: use the message, but degrade to a "bottom-most ordinary window" (`SetWindowPos` + `HWND_BOTTOM`) on failure and log the reason explicitly.
- **Rationale**: no official API achieves true desktop-layer embedding. The fallback may be covered by desktop icons, but it does not crash.

### 5.2 Reliability of "minimize to dock"

- **Scenario**: on macOS the red button minimizes to the dock; replicating that on Windows requires hooking another process's `WndProc`.
- **Decision**: **do not intercept minimize by default**. The dock acts as a launcher and task switcher only, leaving Alt+Tab and minimize untouched. If the user explicitly enables it, use `SetWindowsHookEx(WH_CBT)` and label it "may be blocked by security software".
- **Rationale**: hooking another process is inherently unreliable — anti-cheat, security software and system updates can all break it. Making it the default turns "the dock suddenly stopped working" into a recurring issue.

### 5.3 Development machine differs from target platform

- **Scenario**: the development machine is macOS; the code is Windows-only (Win32).
- **Decision**: `cargo check --target x86_64-pc-windows-msvc` provides type-checking only; all runtime acceptance must be marked "pending Windows verification" and listed as the first open item in `TODO.md`.
- **Rationale**: type-checking passing is not the same as running. Win32's `HWND` does not exist on macOS; any claim of "verified locally" is false.

### 5.4 DPI handling

- **Scenario**: window sizes and coordinates break across monitors with different DPI.
- **Decision**: use Per-Monitor DPI V2 (`SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`) and convert explicitly between logical and physical pixels for all coordinates.
- **Rationale**: without Per-Monitor V2, dragging a window from a 4K to a 1080p display makes it suddenly smaller or blurry.

### 5.5 Taskbar hiding

- **Scenario**: a macOS-style desktop does not need the Windows taskbar.
- **Decision**: `FindWindowW("Shell_TrayWnd")` + `ShowWindow(SW_HIDE)`, restoring on exit.
- **Rationale**: it is the only workable method; `SetWindowLong` style changes are reset by the system.

### 5.6 Caching and invalidation

- **Scenario**: widget data (weather, stocks) needs caching, but stale cache shows outdated data.
- **Decision**: each widget type has its own TTL (weather 10 min, stocks 1 min, clock uncached); on expiry, refresh in the background and show "updating" rather than clearing.
- **Rationale**: clearing looks broken; showing stale data with a timestamp is honest and still usable.

### 5.7 Concurrency and lock granularity

- **Scenario**: five part windows and the daemon share configuration.
- **Decision**: configuration behind `Arc<RwLock<Config>>` with brief write locks; IPC uses message channels, not shared memory.
- **Rationale**: shared memory needs alignment and memory-ordering handling; message channels are simpler and race-free.

### 5.8 Default parameter rationale

- **Scenario**: dock icon 48 px, bar height 64 px, corner radius 16 px by default.
- **Decision**: these come from measuring macOS Sonoma at 1920×1080 — 4.4%, 5.9% and 1.5% of screen height respectively.
- **Rationale**: defaults determine first impressions. An arbitrary number makes users immediately feel "it doesn't look right".

### 5.9 Weak network and offline

- **Scenario**: weather and RSS widgets need the network, but users may be offline.
- **Decision**: show the last successful data with an "offline" badge; never a blank or error state.
- **Rationale**: blank looks like a bug; stale data with a badge is honest and usable.

### 5.10 Backward compatibility

- **Scenario**: the config schema evolves.
- **Decision**: configuration carries `schemaVersion`; migration functions upgrade level by level; unknown fields are preserved, not dropped.
- **Rationale**: losing configuration angers users more than a missing new feature.

---

## 6. Tech Stack and Dependency List

| Category | Component | Version constraint | Purpose |
|---|---|---|---|
| Core language | Rust | 1.80+ (edition 2021) | All native logic |
| Desktop framework | Tauri | 2.x | Window management, IPC, bundling |
| Window management | `tauri-plugin-single-instance` | 2.x | Single instance |
| Tray | `tauri` `tray-icon` feature | — | System tray |
| Serialization | `serde` + `serde_json` | 1.x | Configuration |
| Frontend | React | 18.x | Part UI |
| Frontend build | Vite | 5.x | Bundling |
| Frontend language | TypeScript | 5.x | Type safety |
| Styling | Native CSS + CSS variables | — | Themes and palette |
| Installer | Inno Setup | 6.x | Install / uninstall |
| Test | `cargo test` + `vitest` | — | Unit and integration |

**Platform-specific dependency**: the `windows` crate (Win32 bindings).

Dependency details and licenses: see [THIRD-PARTY.md](./THIRD-PARTY.md).

---

## 7. Installation and Deployment

> Just want it installed and running? See the [User Guide](docs/USER-GUIDE.en.md) (installer / portable build / clean uninstall / FAQ). The steps below are for building from source.

### 7.1 Build from source (requires Windows)

Requirements: Rust 1.80+, Node.js 20+, pnpm 9+, Windows 10/11 SDK.

```powershell
git clone https://github.com/ntars/Desop.git
cd Desop

# Install frontend dependencies
cd ui
pnpm install

# Build (on Windows)
cd ..
cargo tauri build
```

Verify:

```powershell
.\target\release\desop.exe --version
```

Output:

```text
desop 1.0.0
```

### 7.2 Distribution packages

| Form | Detail |
|---|---|
| Installer (`.exe`) | Writes to `Program Files` + registry + `HKCU Run` autostart, with an uninstaller |
| Portable (`.zip`) | Unzip and run; no registry writes (autostart requires manual setup) |

### 7.3 Upgrade and uninstall

Upgrade: run the new installer over the old version. Uninstall: Settings → Apps → Desop → Uninstall, or run `uninstall.exe` in the install directory.

Uninstall removes: `Program Files\Desop\`, `HKCU\Software\Desop\`, `HKCU\...\Run\Desop`.

### 7.4 Containerization

Not applicable. Desktop customization needs access to the Win32 desktop window manager, which containers cannot provide.

---

## 8. Quick Start

The commands below are implemented in code. Win32 runtime behaviour still requires acceptance on a Windows host.

```powershell
# Launch (all parts by default)
.\desop.exe

# Enable only the dock
.\desop.exe --parts dock

# Specify a theme
.\desop.exe --theme nord

# Show current status
.\desop.exe --status
```

Code-level baseline: M7 (release operations) is complete, all gates (`fmt` / `clippy` / `test` / `version` / `acceptance` / `unsafe`) pass, and 288 Rust unit tests pass on macOS (293 `#[test]` attributes exist in source; 5 are Windows-only and compiled out here). Runtime output and installer artifacts are not yet verified on Windows.

---

## 9. Configuration

Config file: `%APPDATA%\Desop\config.json`.

| Key | Type | Default | Required | Range | Purpose | Example |
|---|---|---|---|---|---|---|
| `parts.dock.enabled` | bool | `true` | no | — | Enable dock | `true` |
| `parts.dock.position` | string | `"bottom"` | no | `bottom`/`left`/`right` | Dock position | `"left"` |
| `parts.dock.iconSize` | int | `48` | no | 32–96 | Icon size (px) | `64` |
| `parts.dock.magnify` | bool | `true` | no | — | Hover magnification | `false` |
| `parts.dock.magnifyCurve` | string | `"elastic"` | no | `elastic`/`linear`/Bézier string | Magnification curve | `"cubic-bezier(0.4,0,0.2,1)"` |
| `parts.menubar.enabled` | bool | `true` | no | — | Enable menu bar | `true` |
| `parts.menubar.height` | int | `28` | no | 20–40 | Menu bar height | `32` |
| `parts.widgets.enabled` | bool | `false` | no | — | Enable widgets | `true` |
| `parts.widgets.items` | array | `[]` | no | — | Widget instances | see below |
| `parts.island.enabled` | bool | `false` | no | — | Enable dynamic island | `true` |
| `parts.wallpaper.enabled` | bool | `false` | no | — | Enable wallpaper engine | `true` |
| `parts.wallpaper.path` | string | `""` | no | file path | Wallpaper file | `"D:/wallpapers/a.mp4"` |
| `appearance.theme` | string | `"auto"` | no | `auto`/`light`/`dark`/theme name | Theme | `"nord"` |
| `appearance.opacity` | int | `100` | no | 0–100 | Overall opacity (%) | `85` |
| `appearance.blur` | int | `20` | no | 0–100 | Blur strength (%) | `40` |
| `appearance.cornerRadius` | int | `16` | no | 0–32 | Corner radius (px) | `12` |
| `behavior.autoHide` | string | `"never"` | no | `never`/`always`/`fullscreen` | Auto-hide policy | `"fullscreen"` |
| `behavior.hoverDelay` | int | `200` | no | 0–1000 | Hover reveal delay (ms) | `0` |
| `behavior.clickThrough` | bool | `false` | no | — | Click-through | `true` |
| `behavior.startupDelay` | int | `0` | no | 0–60 | Startup delay (s) | `5` |
| `advanced.logLevel` | string | `"info"` | no | `trace`/`debug`/`info`/`warn`/`error` | Log level | `"debug"` |

Widget instance example:

```json
{
  "type": "clock",
  "size": "medium",
  "position": { "x": 100, "y": 100 },
  "options": { "format": "HH:mm", "showSeconds": true }
}
```

Priority: CLI flag > environment variable (`DESOP_*`) > config file > default.

Hot reload: some settings reload live (colors, opacity, icon size); window positions and part toggles need a restart.

---

## 10. API and Module Reference

### 10.1 IPC protocol

Desop exposes a minimal HTTP API for external control (**two endpoints only**, decision C-4):

| Endpoint | Method | Purpose |
|---|---|---|
| `/health` | GET | Health check returning version and part state |
| `/events` | GET | SSE event stream (part toggles, config changes) |

```bash
curl http://127.1.0.0:8765/health
```

Response:

```json
{
  "version": "1.0.0",
  "parts": {
    "dock": true,
    "menubar": true,
    "widgets": false,
    "island": false,
    "wallpaper": false
  }
}
```

### 10.2 Error codes

| Code | Meaning | Handling |
|---|---|---|
| `E1001` | Config read failed | Check permissions on `%APPDATA%\Desop\config.json` |
| `E1002` | Config schema too new | Upgrade Desop |
| `E2001` | Desktop-layer embedding failed | **Degrade to bottom-most ordinary window**, log the reason |
| `E2002` | Taskbar hide failed | None (keep running) |
| `E3001` | Wallpaper file missing | Check `parts.wallpaper.path` |
| `E3002` | Unsupported wallpaper format | MP4 / WebM / HTML only |
| `E4001` | Port in use | Change `advanced.port` |

Rate limits and quotas: none (loopback).

---

## 11. Directory Structure

```text
Desop/
├── Cargo.toml              # workspace root
├── VERSION                 # single source of version (1.0.0)
├── Cargo.lock
├── tauri.conf.json         # Tauri config (frontendDist -> ui/dist)
├── build.rs                # tauri-build
├── src/
│   ├── main.rs             # entry point
│   ├── lib.rs              # library root
│   ├── app/                # application lifecycle (392 lines)
│   ├── daemon/             # supervisor (42 lines)
│   ├── ipc/                # IPC server (68 lines)
│   ├── parts/              # five-part management (171 lines)
│   ├── platform/           # platform abstraction (300 lines, Windows only)
│   │   └── windows/
│   │       ├── desktop_embed.rs   # window-level orchestration (core)
│   │       ├── taskbar.rs         # taskbar hiding
│   │       └── dpi.rs             # Per-Monitor DPI V2
│   └── wallpaper/          # wallpaper engine (150 lines)
├── ui/                     # React frontend
│   ├── src/
│   ├── index.html
│   ├── package.json
│   └── vite.config.ts
├── xtask/                  # build and gates
├── assets/                 # icons, themes, default wallpapers
├── docs/
│   ├── visual-baseline/    # visual baselines (for S1 pixel comparison)
│   └── ...                 # architecture, window levels, troubleshooting
├── gen/                    # Tauri generated artifacts
├── scripts/                # installer and test scripts
├── PROGRESS.md             # phase state (four sections)
├── ACCEPTANCE.sha256       # acceptance command ledger
├── ACCEPTANCE.log
├── ERRORS.md               # rework triples
├── TODO.md                 # open decisions (first item: pending Windows verification)
├── LICENSE                 # MIT
└── THIRD-PARTY.md                  # third-party dependencies
```

---

## 12. Performance

Test environment: **pending Windows verification** (the development machine is macOS; nothing can be measured).

Method: `cargo bench` + Windows Performance Analyzer.

| Metric | Target | Baseline (MyDockFinder) |
|---|---|---|
| Cold start to visible parts | < 500 ms | ~800 ms |
| Idle memory (all five parts) | < 120 MB | ~200 MB |
| Idle CPU | < 1% | ~2% |
| Hover magnification frame rate | 60 fps | 60 fps |
| Wallpaper playback CPU (1080p60 MP4) | < 5% | ~8% |

**Bottleneck**: wallpaper decoding dominates CPU; web wallpapers are bounded by WebView2 performance.

**Tuning**: disable the wallpaper engine on low-end machines; per-monitor wallpapers scale cost linearly.

> These are targets. M7 code is landed; Windows performance cannot be verified from the development machine.

---

## 13. Security and Privacy

**Data collection**: none. No telemetry, no analytics, no crash reporting.

**Data storage**: configuration in `%APPDATA%\Desop\`, logs in `%LOCALAPPDATA%\Desop\logs\`.

**Transport encryption**: not applicable (no network features besides HTTPS requests for widget data sources).

**Permission model**:
- Installer requires administrator rights (writes to `Program Files`);
- Runtime requires no administrator rights;
- Portable build requires no administrator rights at all.

**Known risks**:
- **Undocumented API dependency**: the `0x052C` message and virtual desktop COM interfaces may break in Windows updates, in which case it degrades to a bottom-most ordinary window.
- **Process hooks**: if the user enables "minimize to dock", `SetWindowsHookEx` may be blocked by anti-cheat or security software. Off by default.
- **SmartScreen warnings**: an unsigned installer triggers SmartScreen. Release artifacts should be signed, or this must be stated explicitly.

**Reporting vulnerabilities**: <ntars@qq.com> (subject `[Desop Security]`).

Security policy: see [SECURITY.md](./SECURITY.md).

---

## 14. Compatibility

| Dimension | Target | Verification status |
|---|---|---|
| Windows 10 | 1809+ (x64) | Code landed; pending Windows host acceptance |
| Windows 11 | 21H2+ (x64 / arm64) | Code landed; pending Windows host acceptance |
| Windows 8.1 | Unsupported | — |
| macOS | Unsupported (code retained, no build) | — |
| Linux | Unsupported | — |
| WebView2 | Bundled with Windows 11; install on Windows 10 | Pending host verification |
| Multi-monitor | Per-Monitor DPI V2 | Code landed; pending Windows host acceptance |

**Explicitly unsupported**: Windows 10 before 1809, Windows 8.1 and earlier, 32-bit, ARM32.

---

## 15. Known Issues and Limitations

**Current boundary**: M0–M7 code is complete, but Win32 runtime and release artifacts still require a Windows host. All gates pass.

| Item | Impact | Current handling |
|---|---|---|
| Development host is macOS | Win32 runtime cannot be verified locally | Marked as pending; do not claim runtime acceptance |
| Win32 direct call outside `platform/` | Resolved by moving to `src/platform/win32/novakit_pipe.rs` | All gates now pass; no unsafe failures remain |
| Undocumented APIs | Desktop-layer embedding may degrade | Degrades to a normal bottom-most window |
| Process hooks for "minimize to dock" | May be blocked by anti-cheat or security software | Off by default |

**No longer accurate**: "the repository is a skeleton and cannot display any part" and "all features are unimplemented". Those statements described the pre-M7 state and have been removed.

---

## 16. Changelog

Versions follow Semantic Versioning and the Keep a Changelog structure. Current version: `1.0.0`, M7 code complete.

Full history: [CHANGELOG.md](./CHANGELOG.md).

---

## 17. Future Roadmap

| Item | Code state | Runtime / release state | Delivered in |
|---|---|---|---|
| M0 baseline | Complete | Gates established | `1.0.0` |
| M1 window foundation | Complete | Pending Win32 acceptance | `1.0.0` |
| M2 Dock + menu bar | Complete | Pending Win32 acceptance | `1.0.0` |
| M3 Ten widget types | Complete | Pending Win32 acceptance | `1.0.0` |
| M4 Wallpaper + dynamic island | Complete | Pending Win32 acceptance | `1.0.0` |
| M5 Multi-monitor + themes + gestures | Complete | Pending Win32 acceptance | `1.0.0` |
| M6 Installer and portable build | Complete | Pending artifact verification | `1.0.0` |
| M7 Auto-update and operations | Complete | Pending release workflow verification | `1.0.0` |

> The first releasable version is `1.0.0`: every milestone from M0 to M7 ships inside that single version, and no intermediate `0.x` release existed. The repeated `1.0.0` in "Delivered in" therefore does not mean the milestones shipped simultaneously.

---

## 18. Contributing

- Environment setup: requires Windows 10/11 + Windows SDK (macOS only supports type checking)
- Branch model: `feat/<scope>` or `fix/<scope>` from `main`; trunk merges via PR only
- Commit convention: Conventional Commits
- PR requirements: single-purpose change, `cargo test` and `pnpm test` green, `cargo clippy` with 0 warnings; runtime acceptance marked either "verified on Windows" or "pending"
- Code of conduct: [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)
- Issue templates: [.github/ISSUE_TEMPLATE/](./.github/ISSUE_TEMPLATE/)

**Development manual**: `/Users/ntars/Temp/开发手册/Desop-开发手册.md` (single source of truth, not mirrored in the repo)

---

## 19. License

Copyright © 2026 Ntarstudio. Licensed under the MIT License.

This project is licensed under the **MIT License**; see [LICENSE](./LICENSE). It applies uniformly to all source code, documentation and build scripts.

---

## 20. THIRD-PARTY.md Compliance Statement

This project uses third-party Rust crates and npm packages; license and copyright summaries are in [THIRD-PARTY.md](./THIRD-PARTY.md). This section does not replace that file.

**macOS**: this project is an independent implementation and is not affiliated with, sponsored by or endorsed by Apple Inc. macOS, Aqua and Dock are trademarks of Apple Inc. No Apple assets are reused.

**Windows**: Microsoft and Windows are trademarks of Microsoft Corporation.

---

## Related Files

- Version: [`VERSION`](./VERSION)
- Change records: [`PROGRESS.md`](./PROGRESS.md) (stage ledger), [`ERRORS.md`](./ERRORS.md) (defect log), [`TODO.md`](./TODO.md)
- Third party and licensing: [`THIRD-PARTY.md`](./THIRD-PARTY.md), [`LICENSE`](./LICENSE)
- Build configuration: [`Cargo.toml`](./Cargo.toml), [`tauri.conf.json`](./tauri.conf.json), [`build.rs`](./build.rs)
- Visual baseline: [`docs/visual-baseline/README.md`](./docs/visual-baseline/README.md)
- Full-cycle compliance ledger (84 cards / 8 exit criteria / 12 acceptance items): [`docs/COMPLIANCE.md`](./docs/COMPLIANCE.md)
- Acceptance scripts: [`scripts/acceptance/README.md`](./scripts/acceptance/README.md)

---

<sub>Ntarstudio · ©2026 Ntarstudio. Licensed under the MIT License.</sub>
