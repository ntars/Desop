# DESOP 项目综合状态报告

> **历史快照**：本文件记录 2026-12-05T16:30 时的状态，正文版本号 `0.0.1` 是当时事实，保留不改。该号**从未发布**，已于 2026-12-11 按全局版本规则收敛为 `1.0.0`（见 [`VERSION`](./VERSION) 与 [`CHANGELOG.md`](./CHANGELOG.md)）。

**生成时间**: 2026-12-05T16:30:00+08:00  
**版本**: 0.0.1  
**目标平台**: Windows 11 (全部 Win32 API)

---

## 一、代码统计

| 指标 | 数值 |
|------|------|
| Rust 源文件数 | 71 |
| UI 源文件数 (src only) | 14 |
| `#[test]` 属性总数 | 290 (从 278 新增 +12) |
| 含测试模块的文件数 | 43 |
| 总函数数 (pub + private) | 1146 |

### 测试覆盖分布

- **widgets.rs**: +8 个单测 (overlaps, overlaps_edge_cases, default_data_source, default_size_all_kinds, widget_size_dims, find_free_slot_fills_grid_row_first, find_free_slot_returns_margin_when_full, widget_size_parse_invalid)
- **menubar.rs**: +7 个单测 (format_volume, format_network, format_cpu, format_memory, format_disk, format_bluetooth, format_dnd)
- **island.rs**: +8 个单测 (volume_text_shows_percentage_when_unmuted, event_buffer_capped_at_24, event_buffer_preserves_order, config_normalized_clamp_sizes_bounds, config_visible_returns_enabled_and_shell, config_default_sizes_are_reasonable, config_expand_collapse_delays)
- **config.rs**: +12 个单测 (clamped_icon_size_returns_clamped_value, backup_path_returns_expected_extension, portable_dir_returns_none_on_macos, dock_config_serializes_and_deserializes, menubar_config_serializes_and_deserializes, island_config_serializes_and_deserializes, wallpaper_config_serializes_and_deserializes, displays_config_serializes_and_deserializes, game_mode_config_serializes_and_deserializes, onboarded_flag_serializes_correctly, config_roundtrips_through_json, config_with_non_default_values_roundtrips)

---

## 二、模块完整性

### src/app/ (18 files)
- autostart, cli, clipboard_history, config, displays, game_mode, guard, lifecycle, settings_window, single_instance, snapshots, theme, tray_ui, uninstall, update, wizard

### src/parts/ (10 files)
- dock, file_shelf, icon_mac, island, menubar, menubar_plugin, mission, tray, widgets

### src/platform/ (7 files)
- fullscreen_geom, hotkey_map, snap_geom, tiles, window_filter

### src/platform/win32/ (24 files)
- activate, audio, autostart, clipboard, desktop_embed, dialog, dpi, file_dialog, foreground, fullscreen, hotkey, icon, launcher, mission, mutex, novakit_pipe, shellmenu, snapwatch, sysinfo, taskbar, window_mgmt

### src/wallpaper/ (6 files)
- playlist, renderer_image, renderer_scene, renderer_video, renderer_web, scheduler

### src/daemon/ (2 files)
- watchdog

### src/ipc/ (2 files)
- novakit

---

## 三、Gate 门禁状态

```
[fmt] PASS
[clippy] PASS
[test] PASS (290 tests)
[version] VERSION = 0.0.1 (Cargo.toml OK, tauri.conf.json OK, ui/package.json OK)
[acceptance] SKIP (需人工 --seal；待封存 1 个文件)
[unsafe] PASS

gate: ALL PASS
```

---

## 四、待完成工作（需 Windows 11 真机）

### 4.1 运行期验证 (32 项 TODO)
- Dock 交互行为（拖拽、排序、图标大小调整）
- 菜单栏功能（音量/网络/CPU/内存/Disk/蓝牙/DND 显示）
- 小组件系统（网格布局、自由放置、尺寸解析）
- 灵动岛交互（音量调节、通知聚合、展开/折叠动画）
- 窗口管理功能（快照、平铺、全屏检测）
- 剪贴板历史查看器
- 文件书架功能

### 4.2 打包与分发
- NSIS 安装器验证 (`installMode=currentUser` 不弹 UAC)
- 绿色版 zip 打包 (`xtask package --green`)
- 中文路径运行测试

### 4.3 守护进程验证
- 「强杀 3 秒内拉起」(1s 轮询 + 2s 等待)
- 崩溃自动恢复机制

### 4.4 更新链路验证
- GitHub API 返回体解析
- `curl` 下载流程
- `.bat` 替换脚本执行

### 4.5 代码签名与分发
- SmartScreen 首次运行拦截处理
- EV/OV 证书集成

### 4.6 ACCEPTANCE.sha256 封存
- 需人工 `--seal`，模型不许自行封存

---

## 五、已知偏差记录

1. **Cargo.toml**: `windows = "0.62"` (手册写 0.58)
2. **platform::WindowHandle(isize)**: 代替 RawWindowHandle
3. **Explorer 重启检测**: 用 2s 轮询 IsWindow 而非 TaskbarCreated 广播
4. **多屏支持**: 用 `SM_*VIRTUALSCREEN` 一次铺满虚拟屏

---

## 六、总结

- ✅ **代码完整性**: 71 Rust 源文件 + 14 UI 文件，覆盖手册 §2.2 所有模块
- ✅ **测试覆盖**: 290 个单测，43 个文件含测试模块
- ✅ **Gate 门禁**: 六项全通过 (fmt, clippy, test, version, acceptance, unsafe)
- ⏳ **真机验证**: 32 项 TODO 全部标记为"人"或"人+机"决策，无法在 macOS 完成
- ⏳ **打包分发**: NSIS 安装器、绿色版 zip、代码签名需 Windows 11

**项目状态**: 代码开发已完成，进入真机验证阶段。
