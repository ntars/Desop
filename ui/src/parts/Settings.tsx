import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Wizard from "./Wizard";
import AppSettings from "./AppSettings";
import { listen } from "@tauri-apps/api/event";
import { setPreset, setTheme, resetTheme } from "../theme/ThemeProvider";
import { applyTheme, isModified, PRESETS, PRESET_KEYS, type Theme } from "../theme/tokens";

/**
 * 设置窗口（M5 承载壁纸页）。M6/M7 会在这里继续长「主题 / 多屏 / 关于」分区，
 * 所以顶部用分区而不是单页表单——后面加分区不需要动现有结构。
 */

type Kind = "image" | "video" | "web" | "scene";
type Fill = "cover" | "contain" | "stretch" | "tile" | "center";

interface WallpaperConfig {
  kind: Kind;
  source: string;
  fill: Fill;
  fps: number;
  muted: boolean;
  volume: number;
  looping: boolean;
  web_input: boolean;
}

interface EngineSlot {
  monitor: string;
  config: WallpaperConfig;
}

interface MonitorView {
  id: string;
  width: number;
  height: number;
  x: number;
  y: number;
  scale: number;
  primary: boolean;
}

interface Playlist {
  entries: string[];
  /** "sequential" | "shuffle" */
  order: "sequential" | "shuffle";
  /** 切换间隔（秒），后端夹在 10–86400 */
  intervalSec: number;
  enabled: boolean;
}

interface WallpaperState {
  slots: EngineSlot[];
  paused: boolean;
  fullscreen: boolean;
  monitors: MonitorView[];
  primary: string;
  playlist: Playlist;
  playlist_running: boolean;
}

const DEFAULT_CFG: WallpaperConfig = {
  kind: "image",
  source: "",
  fill: "cover",
  fps: 30,
  muted: true,
  volume: 0,
  looping: true,
  web_input: false,
};

const KIND_LABEL: Record<Kind, string> = {
  image: "静态图片",
  video: "动态视频",
  web: "网页",
  scene: "自研场景",
};

const FILL_LABEL: Record<Fill, string> = {
  cover: "铺满（裁切）",
  contain: "完整（留边）",
  stretch: "拉伸",
  tile: "平铺",
  center: "居中",
};

type DisplayEntry = {
  id: string;
  name: string;
  primary: boolean;
  scale: number;
  compact: boolean;
  dock: boolean;
  menubar: boolean;
  widgets: boolean;
  island: boolean;
};

const CSS: Record<string, React.CSSProperties> = {
  page: {
    position: "fixed",
    inset: 0,
    display: "flex",
    flexDirection: "column",
    background: "var(--ds-color-bg)",
    color: "var(--ds-color-text)",
    fontFamily: '"Segoe UI", system-ui, -apple-system, sans-serif',
    fontSize: 13,
    userSelect: "none",
  },
  tabs: {
    display: "flex",
    gap: 2,
    padding: "10px 14px 0",
    borderBottom: "1px solid var(--ds-color-line)",
    background: "var(--ds-color-surface)",
  },
  tab: {
    padding: "8px 14px",
    borderRadius: "8px 8px 0 0",
    cursor: "pointer",
    color: "var(--ds-color-text-muted)",
  },
  tabActive: { background: "var(--ds-color-bg)", color: "var(--ds-color-text)", borderTop: "1px solid var(--ds-color-line)" },
  body: { flex: 1, overflowY: "auto", padding: 18 },
  card: {
    background: "var(--ds-color-surface)",
    border: "1px solid var(--ds-color-line)",
    borderRadius: 10,
    padding: 16,
    marginBottom: 14,
  },
  h: { fontSize: 13, fontWeight: 600, marginBottom: 12, color: "var(--ds-color-text)" },
  row: { display: "flex", alignItems: "center", gap: 12, marginBottom: 12 },
  label: { width: 96, color: "var(--ds-color-text-muted)", flexShrink: 0 },
  input: {
    flex: 1,
    background: "var(--ds-color-surface-2)",
    border: "1px solid var(--ds-color-surface-2)",
    borderRadius: 6,
    color: "var(--ds-color-text)",
    padding: "6px 8px",
    fontFamily: "inherit",
    fontSize: 13,
    outline: "none",
  },
  btn: {
    background: "var(--ds-color-surface-2)",
    border: "1px solid var(--ds-color-surface-2)",
    borderRadius: 6,
    color: "var(--ds-color-text)",
    padding: "6px 12px",
    cursor: "pointer",
    fontSize: 12,
  },
  btnPrimary: { background: "var(--ds-color-accent)", borderColor: "var(--ds-color-accent)", color: "var(--ds-color-on-accent)" },
  btnDanger: { background: "var(--ds-color-danger-bg)", borderColor: "var(--ds-color-danger-bg)", color: "var(--ds-color-danger)" },
  hint: { color: "var(--ds-color-text-muted)", fontSize: 11, marginTop: 6 },
  grid: { display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(200px, 1fr))", gap: 10 },
  mono: { fontFamily: "ui-monospace, Consolas, monospace", fontSize: 12 },
};

function Switch({ on }: { on: boolean }) {
  return (
    <span
      style={{
        width: 34,
        height: 18,
        borderRadius: 9,
        background: on ? "var(--ds-color-accent)" : "var(--ds-color-surface-2)",
        position: "relative",
        display: "inline-block",
        transition: "background .15s",
      }}
    >
      <span
        style={{
          position: "absolute",
          top: 2,
          left: on ? 18 : 2,
          width: 14,
          height: 14,
          borderRadius: 7,
          background: "var(--ds-color-on-accent)",
          transition: "left .15s",
        }}
      />
    </span>
  );
}

export default function Settings() {
  const [tab, setTab] = useState<"appearance" | "displays" | "wallpaper" | "playlist" | "app">(
    "appearance",
  );
  const [theme, setThemeState] = useState<Theme>(PRESETS.dark);
  const [profiles, setProfiles] = useState<{ name: string; savedAt: number }[]>([]);
  const [profileName, setProfileName] = useState("");
  const [page, setPage] = useState<string>(
    () => new URLSearchParams(window.location.search).get("page") ?? "",
  );
  const [displays, setDisplays] = useState<{ entries: DisplayEntry[]; autoCompact: boolean }>({
    entries: [],
    autoCompact: true,
  });
  const [state, setState] = useState<WallpaperState | null>(null);
  const [cfg, setCfg] = useState<WallpaperConfig>(DEFAULT_CFG);
  const [monitor, setMonitor] = useState<string>("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string>("");
  const [list, setList] = useState<Playlist>({
    entries: [],
    order: "sequential",
    intervalSec: 600,
    enabled: false,
  });
  const [listText, setListText] = useState("");
  const [sceneInfo, setSceneInfo] = useState<string>("");

  const refresh = useCallback(async () => {
    try {
      const s = await invoke<WallpaperState>("wp_state");
      setState(s);
      setList(s.playlist);
      setListText(s.playlist.entries.join("\n"));
      const own = s.slots.find((x) => x.monitor === (monitor || s.primary));
      if (own) setCfg(own.config);
    } catch (e) {
      setMsg(String(e));
    }
  }, [monitor]);

  useEffect(() => {
    invoke<Theme>("theme_state").then(setThemeState).catch(() => {});
    invoke<{ name: string; savedAt: number }[]>("profile_list").then(setProfiles).catch(() => {});
    invoke<{ entries: DisplayEntry[]; autoCompact: boolean }>("displays_state")
      .then(setDisplays)
      .catch(() => {});
    const unListen = listen<Theme>("theme:change", (e) => setThemeState(e.payload));
    return () => {
      unListen.then((f) => f()).catch(() => {});
    };
  }, []);

  useEffect(() => {
    refresh();
    const un: Array<() => void> = [];
    (async () => {
      un.push(await listen<WallpaperState>("wp:state", (e) => setState(e.payload)));
    })().catch(() => {});
    return () => un.forEach((f) => f());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!state) return;
    const own = state.slots.find((x) => x.monitor === (monitor || state.primary));
    setCfg(own ? own.config : DEFAULT_CFG);
  }, [monitor, state]);

  const monitors = state?.monitors ?? [];
  const paused = state?.paused ?? false;
  const running = state?.playlist_running ?? false;

  const patch = useMemo(() => ({ ...cfg }), [cfg]);

  // 主题提交：本地立刻上色（滑杆手感），160ms 后再落盘 + 广播。
  const themeTimer = useRef<number | null>(null);
  function commitTheme(next: Theme) {
    setThemeState(next);
    applyTheme(next);
    if (themeTimer.current) window.clearTimeout(themeTimer.current);
    themeTimer.current = window.setTimeout(() => {
      setTheme(next)
        .then(setThemeState)
        .catch((e) => setMsg(String(e)));
    }, 160);
  }

  function patchTheme<K extends keyof Theme>(k: K, v: Theme[K]) {
    commitTheme({ ...theme, [k]: v });
  }

  function set<K extends keyof WallpaperConfig>(k: K, v: WallpaperConfig[K]) {
    setCfg((c) => ({ ...c, [k]: v }));
  }

  async function pickFile() {
    try {
      const p = await invoke<string | null>("wp_pick");
      if (p) {
        set("source", p);
        setMsg("");
      }
    } catch (e) {
      setMsg(String(e));
    }
  }

  async function apply() {
    setBusy(true);
    try {
      await invoke("wp_set", { monitor: monitor || null, config: patch });
      setMsg("已应用");
      await refresh();
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function clearSlot() {
    setBusy(true);
    try {
      await invoke("wp_clear", { monitor: monitor || null });
      setMsg("已清空该屏");
      await refresh();
    } finally {
      setBusy(false);
    }
  }

  async function loadSceneExample() {
    try {
      const scene = await invoke<{ layers: unknown[]; size: { width: number; height: number } }>(
        "wp_scene_example",
      );
      setSceneInfo(`示例场景合法：${scene.layers.length} 层，${scene.size.width}×${scene.size.height}`);
    } catch (e) {
      setSceneInfo(String(e));
    }
  }

  async function validateScene() {
    if (!cfg.source) {
      setSceneInfo("先选一个 .scene / .json 文件");
      return;
    }
    try {
      const scene = await invoke<{ layers: unknown[]; size: { width: number; height: number } }>(
        "wp_scene_load",
        { path: cfg.source },
      );
      setSceneInfo(`校验通过：${scene.layers.length} 层，${scene.size.width}×${scene.size.height}`);
    } catch (e) {
      setSceneInfo(`校验失败：${e}`);
    }
  }

  async function togglePause() {
    await invoke("wp_pause", { paused: !paused });
    await refresh();
  }

  async function saveList(next: Partial<Playlist>) {
    const merged: Playlist = { ...list, ...next };
    setList(merged);
    if (next.entries === undefined && listText !== merged.entries.join("\n")) {
      merged.entries = listText.split("\n").map((s) => s.trim()).filter(Boolean);
    }
    await invoke("wp_playlist_set", { list: merged });
    await refresh();
  }

  // 首次运行向导与设置页同一个窗口，靠 `?page=wizard` 或 `desop:goto` 事件切换
  useEffect(() => {
    const h = (e: Event) => setPage((e as CustomEvent).detail as string);
    window.addEventListener("desop:goto", h);
    return () => window.removeEventListener("desop:goto", h);
  }, []);

  if (page === "wizard") return <Wizard onDone={() => setPage("")} />;

  return (
    <div style={CSS.page}>
      <div style={CSS.tabs}>
        {(["appearance", "displays", "wallpaper", "playlist", "app"] as const).map((t) => (
          <div
            key={t}
            onClick={() => setTab(t)}
            style={{ ...CSS.tab, ...(tab === t ? CSS.tabActive : {}) }}
          >
            {t === "appearance"
              ? "外观"
              : t === "displays"
                ? "多屏"
                : t === "wallpaper"
                  ? "壁纸"
                  : t === "playlist"
                    ? "播放列表"
                    : "应用"}
          </div>
        ))}
        <div style={{ flex: 1 }} />
        <div style={{ ...CSS.tab, color: "var(--ds-color-text-muted)", cursor: "default" }}>
          {state?.fullscreen ? "全屏中（已暂停）" : paused ? "已暂停" : "运行中"}
        </div>
      </div>

      <div style={CSS.body}>
        {tab === "app" && <AppSettings />}
        {tab === "appearance" && (
          <>
            <div style={CSS.card}>
              <div style={CSS.h}>内置主题（§6.13.1：只有两套）</div>
              <div style={CSS.grid}>
                {PRESET_KEYS.map((k) => {
                  const p = PRESETS[k];
                  const active = theme.preset === k;
                  return (
                    <div
                      key={k}
                      onClick={() =>
                        setPreset(k)
                          .then(setThemeState)
                          .catch((e) => setMsg(String(e)))
                      }
                      style={{
                        borderRadius: 10,
                        padding: 10,
                        cursor: "pointer",
                        background: p.background,
                        color: p.text,
                        border: active ? "2px solid " + p.accent : "1px solid var(--ds-color-line)",
                      }}
                    >
                      <div style={{ fontWeight: 600, marginBottom: 6 }}>
                        {k === "light" ? "浅色" : "深色"}
                        {active && <span style={{ color: p.accent }}> · 当前</span>}
                      </div>
                      <div style={{ display: "flex", gap: 4 }}>
                        {[p.background, p.accent, p.accentAlt, p.text].map((c, i) => (
                          <span
                            key={i}
                            style={{
                              width: 18,
                              height: 18,
                              borderRadius: 4,
                              background: c,
                              border: "1px solid rgba(128,128,128,.4)",
                            }}
                          />
                        ))}
                      </div>
                    </div>
                  );
                })}
              </div>
              {isModified(theme) && (
                <div style={CSS.hint}>当前配色已偏离预设默认值（切预设时会保留这些改动）</div>
              )}
            </div>

            <div style={CSS.card}>
              <div style={CSS.h}>调色</div>
              {(
                [
                  ["accent", "主色", "高亮 / 选中 / 进度条"],
                  ["accentAlt", "强调色", "通知红点 / 警告态"],
                  ["background", "背景色", "面板底色"],
                  ["text", "文字色", "正文与标题"],
                ] as Array<[keyof Theme, string, string]>
              ).map(([key, label, hint]) => (
                <div style={CSS.row} key={String(key)}>
                  <div style={CSS.label}>{label}</div>
                  <input
                    type="color"
                    value={String(theme[key])}
                    onChange={(e) => patchTheme(key, e.target.value as never)}
                    style={{
                      width: 44,
                      height: 28,
                      padding: 0,
                      border: "1px solid var(--ds-color-line)",
                      borderRadius: 6,
                      background: "transparent",
                    }}
                  />
                  <input
                    style={{ ...CSS.input, ...CSS.mono, maxWidth: 140 }}
                    value={String(theme[key])}
                    onChange={(e) => patchTheme(key, e.target.value as never)}
                  />
                  <span style={CSS.hint}>{hint}</span>
                </div>
              ))}
              <div style={{ ...CSS.row, marginBottom: 0 }}>
                <button
                  style={CSS.btn}
                  onClick={() =>
                    resetTheme()
                      .then(setThemeState)
                      .catch((e) => setMsg(String(e)))
                  }
                >
                  恢复默认（深色）
                </button>
              </div>
            </div>

            <div style={CSS.card}>
              <div style={CSS.h}>透明度与模糊（T-M6-04）</div>
              <div style={CSS.row}>
                <div style={CSS.label}>毛玻璃强度</div>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={theme.glassStrength}
                  onChange={(e) => patchTheme("glassStrength", Number(e.target.value))}
                  style={{ flex: 1, accentColor: "var(--ds-color-accent)" }}
                />
                <span style={{ ...CSS.mono, width: 46, textAlign: "right" }}>
                  {theme.glassStrength}%
                </span>
              </div>
              <div style={{ ...CSS.row, marginBottom: 0 }}>
                <div style={CSS.label}>整体透明度</div>
                <input
                  type="range"
                  min={30}
                  max={100}
                  value={theme.opacity}
                  onChange={(e) => patchTheme("opacity", Number(e.target.value))}
                  style={{ flex: 1, accentColor: "var(--ds-color-accent)" }}
                />
                <span style={{ ...CSS.mono, width: 46, textAlign: "right" }}>{theme.opacity}%</span>
              </div>
            </div>

            <div style={CSS.card}>
              <div style={CSS.h}>圆角与阴影（T-M6-05）</div>
              <div style={CSS.row}>
                <div style={CSS.label}>圆角</div>
                <input
                  type="range"
                  min={0}
                  max={24}
                  value={theme.cornerRadius}
                  onChange={(e) => patchTheme("cornerRadius", Number(e.target.value))}
                  style={{ flex: 1, accentColor: "var(--ds-color-accent)" }}
                />
                <span style={{ ...CSS.mono, width: 46, textAlign: "right" }}>
                  {theme.cornerRadius}px
                </span>
              </div>
              <div style={CSS.row}>
                <div style={CSS.label}>高对比</div>
                <Switch on={theme.contrastBoost} />
                <button
                  style={CSS.btn}
                  onClick={() => patchTheme("contrastBoost", !theme.contrastBoost)}
                >
                  {theme.contrastBoost ? "关闭" : "开启"}
                </button>
                <span style={CSS.hint}>原「高对比主题」已降级为此开关（§6.13.1）</span>
              </div>
              <div style={{ ...CSS.row, marginBottom: 0 }}>
                <div style={CSS.label}>阴影强度</div>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={theme.shadow}
                  onChange={(e) => patchTheme("shadow", Number(e.target.value))}
                  style={{ flex: 1, accentColor: "var(--ds-color-accent)" }}
                />
                <span style={{ ...CSS.mono, width: 46, textAlign: "right" }}>{theme.shadow}%</span>
              </div>
            </div>

            <div style={CSS.card}>
              <div style={CSS.h}>动效（T-M6-06）</div>
              <div style={CSS.row}>
                <div style={CSS.label}>放大曲线</div>
                {(["spring", "ease", "linear"] as const).map((c) => (
                  <button
                    key={c}
                    onClick={() => patchTheme("motion", { ...theme.motion, scaleCurve: c })}
                    style={{
                      ...CSS.btn,
                      background:
                        theme.motion.scaleCurve === c ? "var(--ds-color-accent)" : undefined,
                      borderColor:
                        theme.motion.scaleCurve === c ? "var(--ds-color-accent)" : undefined,
                      color:
                        theme.motion.scaleCurve === c ? "var(--ds-color-on-accent)" : undefined,
                    }}
                  >
                    {c === "spring" ? "弹簧" : c === "ease" ? "缓出" : "线性"}
                  </button>
                ))}
              </div>
              <div style={CSS.row}>
                <div style={CSS.label}>放大倍数</div>
                <input
                  type="range"
                  min={1}
                  max={2.5}
                  step={0.05}
                  value={theme.motion.scaleFactor}
                  onChange={(e) =>
                    patchTheme("motion", { ...theme.motion, scaleFactor: Number(e.target.value) })
                  }
                  style={{ flex: 1, accentColor: "var(--ds-color-accent)" }}
                />
                <span style={{ ...CSS.mono, width: 46, textAlign: "right" }}>
                  {theme.motion.scaleFactor.toFixed(2)}×
                </span>
              </div>
              <div style={CSS.row}>
                <div style={CSS.label}>岛形变时长</div>
                <input
                  type="range"
                  min={80}
                  max={1000}
                  step={20}
                  value={theme.motion.islandDuration}
                  onChange={(e) =>
                    patchTheme("motion", { ...theme.motion, islandDuration: Number(e.target.value) })
                  }
                  style={{ flex: 1, accentColor: "var(--ds-color-accent)" }}
                />
                <span style={{ ...CSS.mono, width: 46, textAlign: "right" }}>
                  {theme.motion.islandDuration}ms
                </span>
              </div>
              <div style={CSS.row}>
                <div style={CSS.label}>过渡时长</div>
                <input
                  type="range"
                  min={0}
                  max={600}
                  step={20}
                  value={theme.motion.transition}
                  onChange={(e) =>
                    patchTheme("motion", { ...theme.motion, transition: Number(e.target.value) })
                  }
                  style={{ flex: 1, accentColor: "var(--ds-color-accent)" }}
                />
                <span style={{ ...CSS.mono, width: 46, textAlign: "right" }}>
                  {theme.motion.transition}ms
                </span>
              </div>
              <div style={{ ...CSS.row, marginBottom: 0 }}>
                <div style={CSS.label}>减少动效</div>
                <div
                  onClick={() =>
                    patchTheme("motion", { ...theme.motion, reduceMotion: !theme.motion.reduceMotion })
                  }
                  style={{ cursor: "pointer" }}
                >
                  <Switch on={theme.motion.reduceMotion} />
                </div>
                <span style={CSS.hint}>开启后过渡归零、岛形变压到 80ms（无障碍）</span>
              </div>
            </div>

            <div style={CSS.card}>
              <div style={CSS.h}>配置快照（T-M6-07）</div>
              <div style={CSS.row}>
                <div style={CSS.label}>快照名</div>
                <input
                  style={CSS.input}
                  value={profileName}
                  placeholder="例如：工作、游戏、演示"
                  maxLength={40}
                  onChange={(e) => setProfileName(e.target.value)}
                />
                <div
                  style={CSS.btnPrimary}
                  onClick={() => {
                    const name = profileName.trim();
                    if (!name) return setMsg("先给快照起个名字");
                    invoke<{ name: string; savedAt: number }[]>("profile_save", { name })
                      .then((l) => {
                        setProfiles(l);
                        setMsg(`已保存快照「${name}」`);
                      })
                      .catch((e) => setMsg(String(e)));
                  }}
                >
                  保存当前
                </div>
              </div>
              {profiles.length === 0 && (
                <div style={CSS.hint}>
                  还没有快照。保存后可在「工作 / 游戏」两套布局间一键切换，也能导出成文件带走。
                </div>
              )}
              {profiles.map((p) => (
                <div key={p.name} style={{ ...CSS.row, marginBottom: 8 }}>
                  <div style={{ width: 140, overflow: "hidden", textOverflow: "ellipsis" }}>
                    {p.name}
                  </div>
                  <div style={{ ...CSS.hint, marginTop: 0, flex: 1 }}>
                    {new Date(p.savedAt * 1000).toLocaleString()}
                  </div>
                  <div
                    style={CSS.btnPrimary}
                    onClick={() =>
                      invoke("profile_apply", { name: p.name })
                        .then(() => {
                          setMsg(`已切换到「${p.name}」`);
                          return invoke<Theme>("theme_state").then(setThemeState);
                        })
                        .catch((e) => setMsg(String(e)))
                    }
                  >
                    应用
                  </div>
                  <div
                    style={CSS.btn}
                    onClick={() =>
                      invoke<string>("profile_export_auto", { name: p.name })
                        .then((path) => setMsg(`已导出到 ${path}`))
                        .catch((e) => setMsg(String(e)))
                    }
                  >
                    导出
                  </div>
                  <div
                    style={CSS.btnDanger}
                    onClick={() =>
                      invoke<{ name: string; savedAt: number }[]>("profile_delete", { name: p.name })
                        .then(setProfiles)
                        .catch((e) => setMsg(String(e)))
                    }
                  >
                    删除
                  </div>
                </div>
              ))}
              <div style={CSS.row}>
                <div style={CSS.label} />
                <div
                  style={CSS.btn}
                  onClick={() =>
                    invoke<string | null>("file_pick", {
                      title: "导入快照",
                      filters: [["JSON", "*.json"]],
                    })
                      .then((path) => {
                        if (!path) return;
                        return invoke<{ name: string; savedAt: number }[]>("profile_import", {
                          src: path,
                        }).then((l) => {
                          setProfiles(l);
                          setMsg("导入完成");
                        });
                      })
                      .catch((e) => setMsg(String(e)))
                  }
                >
                  从文件导入…
                </div>
                <span style={CSS.hint}>支持单套或多套快照文件</span>
              </div>
              <div style={CSS.hint}>{msg}</div>
            </div>
          </>
        )}

        {tab === "wallpaper" && (
          <>
            <div style={CSS.card}>
              <div style={CSS.h}>目标屏幕</div>
              <div style={CSS.grid}>
                <div
                  onClick={() => setMonitor("")}
                  style={{
                    ...CSS.btn,
                    textAlign: "left",
                    borderColor: monitor === "" ? "var(--ds-color-accent)" : undefined,
                    color: monitor === "" ? "var(--ds-color-on-accent)" : undefined,
                  }}
                >
                  默认（所有屏共用）
                  <div style={CSS.hint}>只配默认时，其它屏都照它显示</div>
                </div>
                {monitors.map((m) => (
                  <div
                    key={m.id}
                    onClick={() => setMonitor(m.id)}
                    style={{
                      ...CSS.btn,
                      textAlign: "left",
                      borderColor: monitor === m.id ? "var(--ds-color-accent)" : undefined,
                      color: monitor === m.id ? "var(--ds-color-on-accent)" : undefined,
                    }}
                  >
                    <span style={CSS.mono}>{m.id || "未命名"}</span>
                    {m.primary && <span style={{ color: "var(--ds-color-ok)" }}> · 主屏</span>}
                    <div style={CSS.hint}>
                      {m.width}×{m.height} @{Math.round(m.scale * 100)}%
                    </div>
                  </div>
                ))}
              </div>
            </div>

            <div style={CSS.card}>
              <div style={CSS.h}>
                壁纸来源
                <span style={{ ...CSS.hint, display: "inline", marginLeft: 8 }}>
                  当前识别为 {KIND_LABEL[cfg.kind]}
                </span>
              </div>
              <div style={CSS.row}>
                <div style={CSS.label}>文件 / URL</div>
                <input
                  style={{ ...CSS.input, ...CSS.mono }}
                  value={cfg.source}
                  placeholder="C:\\Pictures\\wall.png 或 https://example.com/bg.html"
                  onChange={(e) => set("source", e.target.value)}
                />
                <button style={CSS.btn} onClick={pickFile}>
                  选择…
                </button>
              </div>
              <div style={{ ...CSS.row, marginBottom: 0 }}>
                <div style={CSS.label}></div>
                <button style={{ ...CSS.btn, ...CSS.btnPrimary, opacity: busy ? 0.6 : 1 }} onClick={apply}>
                  应用到该屏
                </button>
                <button style={CSS.btn} onClick={clearSlot}>
                  清空该屏
                </button>
                <button style={CSS.btn} onClick={togglePause}>
                  {paused ? "恢复渲染" : "暂停渲染"}
                </button>
                <button
                  style={CSS.btn}
                  onClick={async () => {
                    await invoke("wp_stop");
                    await refresh();
                  }}
                >
                  停止全部
                </button>
              </div>
              {msg && <div style={CSS.hint}>{msg}</div>}
            </div>

            <div style={CSS.card}>
              <div style={CSS.h}>显示参数</div>
              <div style={CSS.row}>
                <div style={CSS.label}>填充</div>
                {(["cover", "contain", "stretch", "tile", "center"] as Fill[]).map((f) => (
                  <button
                    key={f}
                    onClick={() => set("fill", f)}
                    style={{
                      ...CSS.btn,
                      background: cfg.fill === f ? "var(--ds-color-accent)" : undefined,
                      borderColor: cfg.fill === f ? "var(--ds-color-accent)" : undefined,
                      color: cfg.fill === f ? "var(--ds-color-on-accent)" : undefined,
                    }}
                  >
                    {FILL_LABEL[f]}
                  </button>
                ))}
              </div>
              <div style={CSS.row}>
                <div style={CSS.label}>帧率上限</div>
                {[15, 30, 60].map((f) => (
                  <button
                    key={f}
                    onClick={() => set("fps", f)}
                    style={{
                      ...CSS.btn,
                      background: cfg.fps === f ? "var(--ds-color-accent)" : undefined,
                      borderColor: cfg.fps === f ? "var(--ds-color-accent)" : undefined,
                      color: cfg.fps === f ? "var(--ds-color-on-accent)" : undefined,
                    }}
                  >
                    {f} fps
                  </button>
                ))}
                <span style={CSS.hint}>全屏应用时会自动暂停，退出后恢复</span>
              </div>
              <div style={CSS.row}>
                <div style={CSS.label}>静音</div>
                <div onClick={() => set("muted", !cfg.muted)} style={{ cursor: "pointer" }}>
                  <Switch on={cfg.muted} />
                </div>
                <div style={CSS.label}>循环</div>
                <div onClick={() => set("looping", !cfg.looping)} style={{ cursor: "pointer" }}>
                  <Switch on={cfg.looping} />
                </div>
                <div style={CSS.label}>网页接收鼠标</div>
                <div onClick={() => set("web_input", !cfg.web_input)} style={{ cursor: "pointer" }}>
                  <Switch on={cfg.web_input} />
                </div>
              </div>
              <div style={CSS.row}>
                <div style={CSS.label}>音量</div>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={Math.round(cfg.volume * 100)}
                  disabled={cfg.muted}
                  onChange={(e) => set("volume", Number(e.target.value) / 100)}
                  style={{ flex: 1, accentColor: "var(--ds-color-accent)" }}
                />
                <span style={{ ...CSS.mono, width: 42, textAlign: "right" }}>
                  {cfg.muted ? "静音" : `${Math.round(cfg.volume * 100)}%`}
                </span>
              </div>
            </div>

            {cfg.kind === "scene" && (
              <div style={CSS.card}>
                <div style={CSS.h}>自研场景</div>
                <div style={{ ...CSS.row, marginBottom: 6 }}>
                  <button style={CSS.btn} onClick={validateScene}>
                    校验当前文件
                  </button>
                  <button style={CSS.btn} onClick={loadSceneExample}>
                    看内置示例
                  </button>
                </div>
                {sceneInfo && <div style={{ ...CSS.hint, ...CSS.mono }}>{sceneInfo}</div>}
                <div style={CSS.hint}>
                  支持图层：image / video / text / shape / particle；粒子行为 float / rain / snow / orbit。
                  不支持 3D 模型、自定义着色器与音频响应。
                </div>
              </div>
            )}
          </>
        )}

        {tab === "displays" && (
          <>
            <div style={CSS.card}>
              <div style={CSS.h}>{`检测到 ${displays.entries.length} 块屏幕`}</div>
              <div style={CSS.hint}>
                主屏默认全开，副屏默认精简（只留 Dock 与菜单栏）。插拔显示器后 2 秒内自动对齐，
                每块屏的开关按屏名保存，重启后保持。
              </div>
            </div>
            {displays.entries.map((d) => {
              const patch = (next: Partial<DisplayEntry>) =>
                invoke<{ entries: DisplayEntry[]; autoCompact: boolean }>("displays_set", {
                  entry: { ...d, ...next },
                })
                  .then(setDisplays)
                  .catch((e) => setMsg(String(e)));
              return (
                <div key={d.id} style={CSS.card}>
                  <div style={{ ...CSS.row, marginBottom: 10 }}>
                    <div style={{ fontWeight: 600, flex: 1 }}>
                      {d.name}
                      {d.primary && (
                        <span style={{ color: "var(--ds-color-accent)", marginLeft: 8 }}>主屏</span>
                      )}
                    </div>
                    <span style={CSS.hint}>{`${Math.round(d.scale * 100)}% 缩放`}</span>
                  </div>
                  <div style={CSS.row}>
                    <div style={CSS.label}>精简模式</div>
                    <div style={{ cursor: "pointer" }} onClick={() => patch({ compact: !d.compact })}>
                      <Switch on={d.compact} />
                    </div>
                    <span style={CSS.hint}>开时 Dock 只留图标、部件间距收紧</span>
                  </div>
                  {(
                    [
                      ["dock", "Dock", "底部应用栏"],
                      ["menubar", "菜单栏", "顶部状态栏"],
                      ["widgets", "小组件", "时钟 / 天气 / 系统指标"],
                      ["island", "灵动岛", "通知与状态聚合"],
                    ] as const
                  ).map(([key, label, tip]) => (
                    <div key={key} style={CSS.row}>
                      <div style={CSS.label}>{label}</div>
                      <div
                        style={{ cursor: "pointer" }}
                        onClick={() => patch({ [key]: !d[key] } as Partial<DisplayEntry>)}
                      >
                        <Switch on={d[key]} />
                      </div>
                      <span style={CSS.hint}>{tip}</span>
                    </div>
                  ))}
                </div>
              );
            })}
            <div style={CSS.card}>
              <div style={CSS.row}>
                <div style={CSS.label}>自动精简</div>
                <div
                  style={{ cursor: "pointer" }}
                  onClick={() =>
                    invoke<{ entries: DisplayEntry[]; autoCompact: boolean }>("displays_set_all", {
                      cfg: { ...displays, autoCompact: !displays.autoCompact },
                    })
                      .then(setDisplays)
                      .catch((e) => setMsg(String(e)))
                  }
                >
                  <Switch on={displays.autoCompact} />
                </div>
                <span style={CSS.hint}>新插入的副屏自动按精简模式配置</span>
              </div>
              <div style={CSS.hint}>
                {`界面缩放：${Math.round((window.devicePixelRatio || 1) * 100)}%（Per-Monitor DPI V2，改系统缩放后自动跟随）`}
              </div>
              <div style={CSS.hint}>{msg}</div>
            </div>
          </>
        )}

        {tab === "playlist" && (
          <>
            <div style={CSS.card}>
              <div style={CSS.h}>条目（每行一个路径）</div>
              <textarea
                value={listText}
                onChange={(e) => setListText(e.target.value)}
                spellCheck={false}
                style={{ ...CSS.input, ...CSS.mono, minHeight: 160, resize: "vertical" }}
              />
              <div style={{ ...CSS.row, marginTop: 12, marginBottom: 0 }}>
                <button
                  style={{ ...CSS.btn, ...CSS.btnPrimary }}
                  onClick={async () => {
                    const entries = listText.split("\n").map((s) => s.trim()).filter(Boolean);
                    await saveList({ entries });
                  }}
                >
                  保存
                </button>
                <button
                  style={CSS.btn}
                  onClick={async () => {
                    const entries = listText.split("\n").map((s) => s.trim()).filter(Boolean);
                    await saveList({ entries });
                    await invoke("wp_playlist_start");
                    await refresh();
                  }}
                >
                  保存并开始
                </button>
                <button
                  style={CSS.btn}
                  onClick={async () => {
                    await invoke("wp_playlist_stop");
                    await refresh();
                  }}
                >
                  停止
                </button>
                <button
                  style={CSS.btn}
                  onClick={async () => {
                    await invoke("wp_playlist_next");
                    await refresh();
                  }}
                >
                  下一个
                </button>
              </div>
            </div>

            <div style={CSS.card}>
              <div style={CSS.h}>调度</div>
              <div style={CSS.row}>
                <div style={CSS.label}>间隔（秒）</div>
                <input
                  type="number"
                  min={5}
                  value={list.intervalSec}
                  onChange={(e) => setList({ ...list, intervalSec: Number(e.target.value) })}
                  onBlur={() => saveList({ intervalSec: list.intervalSec })}
                  style={{ ...CSS.input, maxWidth: 120 }}
                />
                <span style={CSS.hint}>最少 5 秒</span>
              </div>
              <div style={CSS.row}>
                <div style={CSS.label}>随机播放</div>
                <div
                  onClick={() =>
                    saveList({ order: list.order === "shuffle" ? "sequential" : "shuffle" })
                  }
                  style={{ cursor: "pointer" }}
                >
                  <Switch on={list.order === "shuffle"} />
                </div>
                <div style={CSS.label}>启用</div>
                <div onClick={() => saveList({ enabled: !list.enabled })} style={{ cursor: "pointer" }}>
                  <Switch on={list.enabled} />
                </div>
                <span style={CSS.hint}>{running ? "调度器运行中" : "调度器已停止"}</span>
              </div>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
