# Desop User Guide (0.0.1)

For **users**. Building from source is covered in [README_EN](../README_EN.md).

---

## 1. Install

Two options.

### 1.1 Installer (recommended)

Download `Desop_0.0.1_x64-setup.exe` and run it.

- **No administrator rights**: installs to `%LOCALAPPDATA%\Desop`, writes only `HKCU`.
- The installer bootstraps WebView2 if it is missing (requires network).
- An uninstall entry is created in Settings → Apps, plus a Start menu group.

### 1.2 Portable

Download `Desop-0.0.1-portable.zip`, extract anywhere, run `desop.exe`.

- Config, snapshots and icon cache all live in `data\` next to the exe —
  copying the folder is a complete migration.
- Works from a USB stick, OneDrive, or a path containing non-ASCII characters.
- Portable and installed copies can coexist, but run only one at a time.

> Portable mode is triggered by the presence of `desop-portable.txt` next to the exe;
> without it, configuration goes to `%APPDATA%`.

---

## 2. First run

The settings window opens on a four-step wizard:

1. **Config location** — shows where config lives, with a button to open the folder.
2. **Autostart** — off / registry Run key / scheduled task / Startup folder. The three
   mechanisms are mutually exclusive; switching clears the other two first.
3. **Theme** — light, dark, glass, high contrast. Applied immediately; fine-tune later
   in Settings → Appearance (accent, blur, opacity, radius, shadow, motion).
4. **Dock position** — bottom / left / right.

Click **Start** to finish, or **Skip** and set things up later under Settings → App.

---

## 3. Everyday use

| Part | What it does |
|---|---|
| Dock | Bottom/side icon bar with hover magnification; right-click to pin, unpin, quit |
| Menubar | Top bar showing the foreground app name and menu entries |
| Widgets | Clock, calendar, CPU/memory; draggable |
| Dynamic Island | Center-top capsule merging notifications and playback state |
| Wallpaper | Image, solid, gradient, or animated scene; playlist rotation |
| Multi-display | Per-monitor toggles; secondary screens default to a compact layout |

### Default hotkeys

| Shortcut | Action |
|---|---|
| `Ctrl+Alt+Space` | Toggle Mission Control |
| `Ctrl+Alt+←` / `→` | Previous / next virtual desktop |
| `Ctrl+Alt+I` | Toggle the Dynamic Island |

Rebindable (or disable entirely) under Settings → Appearance.

### Tray

Right-click the tray icon: open settings, pause parts, restore the taskbar, quit.

> **Quit really quits.** The main process writes a farewell marker before exiting so the
> watchdog does not resurrect it.

---

## 4. Updates

Settings → App → Automatic updates → **Check for updates** reads the latest GitHub Release.

- Shows version, publish date, size and release notes.
- Downloading only happens when you press **Download and restart**: the file lands in
  `%TEMP%\Desop-update\`, gets size-checked, then a script replaces the exe after exit.
- Never updates silently, never downloads in the background.
- A check makes exactly one request to the GitHub API.

---

## 5. Uninstall (leave no trace, R-DES-22)

### Installed version

Settings → Apps → Desop → Uninstall.

Removes: program directory, Start menu group, `HKCU\Software\Desop`, all three autostart
mechanisms, and the three Explorer context-menu verbs.

### Portable version

1. Settings → App → Uninstall cleanup → **Clear all traces** (autostart, context menu,
   registry, cache).
2. Delete the extracted folder.

### Manual verification

```powershell
reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Desop
schtasks /Query /TN Desop
dir "%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\Desop.lnk"

reg query "HKCU\Software\Classes\*\shell\Desop"
reg query "HKCU\Software\Classes\Directory\shell\Desop"
reg query "HKCU\Software\Classes\Directory\Background\shell\Desop"

dir "%APPDATA%\cn.ntars.desop"
dir "%LOCALAPPDATA%\cn.ntars.desop"
```

All "not found" means clean. The **Check residue** button runs exactly this.

---

## 6. FAQ

**My taskbar disappeared.**
Tray icon → Restore taskbar. Desop only hides it when explicitly enabled under
Settings → Displays, and restores it on exit.

**What is `desop-watchdog.exe`?**
A crash-recovery helper that relaunches the main process within 3 seconds of a hard kill.
A normal quit does not trigger it. Delete it if you dislike it; everything else still works.

**Dock position change had no effect.**
Window geometry is fixed at startup; restart Desop.

**Blurry text at 150% / 200%.**
Desop declares Per-Monitor DPI V2 and re-lays out when dragged across screens. If text is
still blurry, check that the scale shown in Settings → Displays matches Windows.

**Show the Dock on the second monitor.**
Settings → Displays → pick the screen → enable Dock and turn off Compact.

**Migrating to a new machine.**
Installed: copy `%APPDATA%\cn.ntars.desop`. Portable: copy the whole folder.

**Antivirus flags it.**
Desop writes the registry, spawns a child process and modifies the taskbar — behaviour that
overlaps with greyware heuristics. Releases are unsigned (a code-signing certificate costs
more than this project justifies today), so SmartScreen will ask for "More info → Run anyway"
on first launch.

---

## 7. Privacy

- Offline by default. Every part except network-dependent wallpapers runs locally.
- The only outbound request is the GitHub API call you trigger with **Check for updates**.
- No telemetry, no accounts, no analytics.
- Config and logs stay on your machine; the wizard shows the exact path.

---

## 8. License

MIT or Apache-2.0, at your option. See [LICENSE](../LICENSE) and [LICENSE-MIT](../LICENSE-MIT).
