import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";

/** 与后端 `parts::island` 的 JSON 结构一一对应。 */
interface IslandEvent {
  id: number;
  kind: string;
  title: string;
  detail: string;
  progress: number | null;
  ts: number;
}

interface VolumeView {
  level: number;
  muted: boolean;
}

interface IslandState {
  enabled: boolean;
  parts: {
    shell: boolean;
    system_events: boolean;
    notifications: boolean;
    file_shelf: boolean;
    expand_panel: boolean;
  };
  parts_list: [string, boolean][];
  mode: string;
  collapsed_width: number;
  collapsed_height: number;
  expanded_width: number;
  expanded_height: number;
  duration_ms: number;
  hover_delay: number;
  collapse_delay: number;
  top_offset: number;
  events: IslandEvent[];
  volume: VolumeView | null;
  brightness: number | null;
  now: string;
}

interface ShelfItem {
  path: string;
  name: string;
  size: number;
  added_ms: number;
}

const PART_LABEL: Record<string, string> = {
  shell: "外壳",
  system_events: "系统事件",
  notifications: "通知",
  file_shelf: "文件托盘",
  expand_panel: "展开面板",
};

const KIND_ICON: Record<string, string> = {
  volume: "🔊",
  brightness: "☀",
  media: "▶",
  download: "⬇",
  timer: "⏱",
  recording: "⏺",
  notification: "🔔",
};

/** 系统事件 vs 通知：按 kind 分流，未知 kind 归到通知。 */
const SYSTEM_KINDS = new Set(["volume", "brightness", "media", "download", "timer", "recording"]);

function humanSize(bytes: number): string {
  if (bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB"];
  let v = bytes;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i += 1;
  }
  return `${v.toFixed(v < 10 && i > 0 ? 1 : 0)} ${units[i]}`;
}

function relative(ts: number): string {
  const secs = Math.max(0, Math.round((Date.now() - ts) / 1000));
  if (secs < 60) return `${secs}s`;
  if (secs < 3600) return `${Math.round(secs / 60)}m`;
  return `${Math.round(secs / 3600)}h`;
}

export default function Island() {
  const [state, setState] = useState<IslandState | null>(null);
  const [expanded, setExpanded] = useState(false);
  const [shelf, setShelf] = useState<ShelfItem[]>([]);
  const [timer, setTimer] = useState<{ label: string; left: number; total: number } | null>(null);
  const [toast, setToast] = useState("");
  const [pickedPart, setPickedPart] = useState("notifications");
  const hoverTimer = useRef<number | null>(null);
  const leaveTimer = useRef<number | null>(null);
  const expandedRef = useRef(false);

  const refresh = useCallback(async () => {
    try {
      const raw = await invoke<string>("part_island_state");
      setState(JSON.parse(raw) as IslandState);
    } catch {
      /* 浏览器预览下没有后端 */
    }
  }, []);

  const refreshShelf = useCallback(async () => {
    try {
      const raw = await invoke<string>("part_shelf_list");
      setShelf(JSON.parse(raw) as ShelfItem[]);
    } catch {
      /* 忽略 */
    }
  }, []);

  const applyExpanded = useCallback(
    async (next: boolean) => {
      if (expandedRef.current === next) return;
      expandedRef.current = next;
      setExpanded(next);
      try {
        await invoke<string>("part_island_resize", { expanded: next });
      } catch {
        /* 忽略 */
      }
    },
    []
  );

  useEffect(() => {
    void refresh();
    void refreshShelf();
    const id = window.setInterval(() => void refresh(), 5000);
    return () => window.clearInterval(id);
  }, [refresh, refreshShelf]);

  useEffect(() => {
    const unlisten: (() => void)[] = [];
    let alive = true;
    void listen<IslandEvent>("island:event", (e) => {
      if (!alive) return;
      setState((prev) => (prev ? { ...prev, events: [...prev.events, e.payload].slice(-24) } : prev));
      setToast(e.payload.kind);
      window.setTimeout(() => setToast(""), 1600);
    }).then((un) => unlisten.push(un));
    void listen<{ label: string; left: number; total: number }>("island:timer", (e) => {
      if (alive) setTimer(e.payload.left > 0 ? e.payload : null);
    }).then((un) => unlisten.push(un));
    return () => {
      alive = false;
      unlisten.forEach((f) => f());
    };
  }, []);

  // T-M4-06：文件拖入即暂存。Tauri 的 drag-drop 事件给的是真实路径。
  useEffect(() => {
    let alive = true;
    let un: (() => void) | null = null;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!alive) return;
        if (event.payload.type === "drop") {
          const paths = event.payload.paths ?? [];
          if (paths.length === 0) return;
          void invoke<string>("part_shelf_add", { paths })
            .then((raw) => {
              setShelf(JSON.parse(raw) as ShelfItem[]);
              setPickedPart("file_shelf");
              void applyExpanded(true);
            })
            .catch(() => undefined);
        }
      })
      .then((f) => {
        un = f;
      });
    return () => {
      alive = false;
      un?.();
    };
  }, [applyExpanded]);

  const onEnter = () => {
    if (leaveTimer.current) window.clearTimeout(leaveTimer.current);
    if (!state?.parts.expand_panel) return;
    const delay = state?.hover_delay ?? 120;
    hoverTimer.current = window.setTimeout(() => void applyExpanded(true), delay);
  };

  const onLeave = () => {
    if (hoverTimer.current) window.clearTimeout(hoverTimer.current);
    const delay = state?.collapse_delay ?? 480;
    leaveTimer.current = window.setTimeout(() => void applyExpanded(false), delay);
  };

  const togglePart = async (name: string, value: boolean) => {
    try {
      const raw = await invoke<string>("part_island_parts", { part: name, enabled: value });
      setState(JSON.parse(raw) as IslandState);
      if (name === "shell" && !value) void applyExpanded(false);
    } catch {
      /* 忽略 */
    }
  };

  const notifyTest = async () => {
    try {
      const raw = await invoke<string>("part_island_notify", {
        kind: "notification",
        title: "来自 Desop 的测试通知",
        detail: "这条是自建通知通道",
        progress: null,
      });
      setState(JSON.parse(raw) as IslandState);
    } catch {
      /* 忽略 */
    }
  };

  const doZip = async () => {
    try {
      const dest = await invoke<string>("part_shelf_zip", { dest: null });
      setToast(`已打包 ${dest.split("\\").pop() ?? dest}`);
      window.setTimeout(() => setToast(""), 2400);
    } catch (e) {
      setToast(String(e));
      window.setTimeout(() => setToast(""), 3000);
    }
  };

  const doCopy = async () => {
    try {
      const n = await invoke<number>("part_shelf_copy", { paths: null });
      setToast(`已复制 ${n} 个文件到剪贴板`);
      window.setTimeout(() => setToast(""), 2000);
    } catch (e) {
      setToast(String(e));
      window.setTimeout(() => setToast(""), 3000);
    }
  };

  const clearShelf = async () => {
    try {
      await invoke<string>("part_shelf_clear");
      setShelf([]);
    } catch {
      /* 忽略 */
    }
  };

  if (!state) {
    return <div style={{ position: "fixed", inset: 0, background: "transparent" }} />;
  }

  const { parts } = state;
  const pillW = state.collapsed_width;
  const pillH = state.collapsed_height;
  const sysEvents = state.events.filter((e) => SYSTEM_KINDS.has(e.kind));
  const notes = state.events.filter((e) => !SYSTEM_KINDS.has(e.kind));
  const list = pickedPart === "system_events" ? sysEvents : notes;

  return (
    <div
      style={{
        position: "fixed",
        inset: 0,
        background: "transparent",
        fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif",
        userSelect: "none",
        color: "var(--ds-color-text)",
      }}
      onMouseEnter={onEnter}
      onMouseLeave={onLeave}
    >
      {/* 折叠胶囊：始终顶部居中 */}
      <div
        style={{
          position: "absolute",
          left: "50%",
          top: 0,
          transform: "translateX(-50%)",
          width: pillW,
          height: pillH,
          borderRadius: pillH / 2,
          background: "var(--ds-color-bg-alpha)",
          border: "1px solid var(--ds-color-line)",
          boxShadow: "var(--ds-shadow)",
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          padding: "0 12px",
          boxSizing: "border-box",
          fontSize: 12,
          transition: `border-radius ${state.duration_ms}ms ease, width ${state.duration_ms}ms ease`,
          cursor: "default",
          overflow: "hidden",
        }}
        onDoubleClick={() => void applyExpanded(!expanded)}
      >
        <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <span
            style={{
              width: 6,
              height: 6,
              borderRadius: 3,
              background: parts.system_events ? "var(--ds-color-ok)" : "var(--ds-color-text-muted)",
            }}
          />
          <span style={{ opacity: 0.9 }}>{state.now}</span>
        </span>
        <span style={{ display: "flex", alignItems: "center", gap: 8 }}>
          {state.volume && (
            <span title={state.volume.muted ? "已静音" : "音量"}>
              {state.volume.muted ? "🔇" : "🔊"} {state.volume.level}
            </span>
          )}
          {timer && (
            <span style={{ fontVariantNumeric: "tabular-nums" }}>
              ⏱ {Math.floor(timer.left / 60)}:{String(timer.left % 60).padStart(2, "0")}
            </span>
          )}
          {state.events.length > 0 && (
            <span
              style={{
                minWidth: 16,
                height: 16,
                borderRadius: 8,
                background: "var(--ds-color-accent)",
                fontSize: 10,
                display: "grid",
                placeItems: "center",
                padding: "0 4px",
                boxSizing: "border-box",
              }}
            >
              {state.events.length}
            </span>
          )}
        </span>
      </div>

      {/* 展开面板（T-M4-03） */}
      {expanded && parts.expand_panel && (
        <div
          style={{
            position: "absolute",
            left: "50%",
            top: pillH + 8,
            transform: "translateX(-50%)",
            width: state.expanded_width - 16,
            height: state.expanded_height - pillH - 20,
            borderRadius: 22,
            background: "var(--ds-color-bg-alpha)",
            border: "1px solid var(--ds-color-line)",
            boxShadow: "var(--ds-shadow)",
            backdropFilter: "blur(30px) saturate(180%)",
            padding: 12,
            boxSizing: "border-box",
            display: "flex",
            gap: 10,
            animation: `islandIn ${state.duration_ms}ms ease-out`,
          }}
        >
          {/* 左：分区导航 */}
          <div style={{ width: 108, display: "flex", flexDirection: "column", gap: 4 }}>
            {state.parts_list
              .filter(([k]) => k === "system_events" || k === "notifications" || k === "file_shelf")
              .map(([k, on]) => (
                <button
                  key={k}
                  onClick={() => setPickedPart(k)}
                  disabled={!on}
                  style={{
                    textAlign: "left",
                    padding: "6px 8px",
                    borderRadius: 8,
                    border: "none",
                    background:
                      pickedPart === k ? "var(--ds-color-line)" : "transparent",
                    color: on ? "var(--ds-color-text)" : "var(--ds-color-text-muted)",
                    fontSize: 12,
                    cursor: on ? "pointer" : "default",
                  }}
                >
                  {PART_LABEL[k] ?? k}
                </button>
              ))}
            <div style={{ flex: 1 }} />
            <button
              onClick={notifyTest}
              style={{
                padding: "5px 8px",
                borderRadius: 8,
                border: "1px solid var(--ds-color-line)",
                background: "transparent",
                color: "var(--ds-color-text)",
                fontSize: 11,
                cursor: "pointer",
              }}
            >
              测试通知
            </button>
          </div>

          {/* 中：内容 */}
          <div style={{ flex: 1, overflow: "auto", minWidth: 0 }}>
            {pickedPart === "file_shelf" ? (
              <div>
                <div style={{ display: "flex", gap: 6, marginBottom: 8, flexWrap: "wrap" }}>
                  <SmallButton onClick={doZip} label="打包 zip" />
                  <SmallButton onClick={doCopy} label="复制到剪贴板" />
                  <SmallButton onClick={clearShelf} label="清空" />
                  <SmallButton
                    onClick={() =>
                      void invoke("part_shelf_reveal", { path: null }).catch(() => undefined)
                    }
                    label="在资源管理器显示"
                  />
                </div>
                {shelf.length === 0 ? (
                  <div style={{ opacity: 0.5, fontSize: 12, padding: 8 }}>
                    把文件拖进来暂存（支持多选）
                  </div>
                ) : (
                  shelf.map((it) => (
                    <div
                      key={it.path}
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 8,
                        padding: "6px 8px",
                        borderRadius: 8,
                        fontSize: 12,
                      }}
                    >
                      <span style={{ flex: 1, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                        {it.name}
                      </span>
                      <span style={{ opacity: 0.5 }}>{humanSize(it.size)}</span>
                      <button
                        onClick={() =>
                          void invoke<string>("part_shelf_remove", { path: it.path })
                            .then((raw) => setShelf(JSON.parse(raw) as ShelfItem[]))
                            .catch(() => undefined)
                        }
                        style={{
                          border: "none",
                          background: "transparent",
                          color: "var(--ds-color-danger)",
                          cursor: "pointer",
                          fontSize: 12,
                        }}
                      >
                        ✕
                      </button>
                    </div>
                  ))
                )}
              </div>
            ) : list.length === 0 ? (
              <div style={{ opacity: 0.5, fontSize: 12, padding: 8 }}>暂无记录</div>
            ) : (
              list
                .slice()
                .reverse()
                .map((ev) => (
                  <div
                    key={ev.id}
                    style={{
                      display: "flex",
                      gap: 8,
                      padding: "6px 8px",
                      borderRadius: 8,
                      alignItems: "flex-start",
                    }}
                  >
                    <span style={{ width: 16 }}>{KIND_ICON[ev.kind] ?? "•"}</span>
                    <div style={{ flex: 1, minWidth: 0 }}>
                      <div style={{ fontSize: 12 }}>{ev.title}</div>
                      <div style={{ fontSize: 11, opacity: 0.6 }}>
                        {ev.detail} · {relative(ev.ts)}
                      </div>
                      {ev.progress !== null && (
                        <div
                          style={{
                            height: 3,
                            borderRadius: 2,
                            background: "var(--ds-color-line)",
                            marginTop: 4,
                          }}
                        >
                          <div
                            style={{
                              width: `${Math.round(ev.progress * 100)}%`,
                              height: "100%",
                              borderRadius: 2,
                              background: "var(--ds-color-accent)",
                            }}
                          />
                        </div>
                      )}
                    </div>
                  </div>
                ))
            )}
          </div>

          {/* 右：五个部分开关（T-M4-02） */}
          <div style={{ width: 104, display: "flex", flexDirection: "column", gap: 6 }}>
            <div style={{ fontSize: 11, opacity: 0.5, paddingLeft: 2 }}>组成部分</div>
            {state.parts_list.map(([k, on]) => (
              <label
                key={k}
                style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12 }}
              >
                <input
                  type="checkbox"
                  checked={on}
                  onChange={(e) => void togglePart(k, e.target.checked)}
                  style={{ accentColor: "var(--ds-color-accent)" }}
                />
                {PART_LABEL[k] ?? k}
              </label>
            ))}
            {state.brightness !== null && (
              <div style={{ fontSize: 11, opacity: 0.55, marginTop: 6 }}>亮度 {state.brightness}%</div>
            )}
          </div>
        </div>
      )}

      {toast && (
        <div
          style={{
            position: "absolute",
            left: "50%",
            bottom: 10,
            transform: "translateX(-50%)",
            background: "var(--ds-color-bg-alpha)",
            border: "1px solid var(--ds-color-line)",
            borderRadius: 12,
            padding: "6px 12px",
            fontSize: 11,
            whiteSpace: "nowrap",
          }}
        >
          {toast}
        </div>
      )}

      <style>{`
        @keyframes islandIn {
          from { opacity: 0; transform: translateX(-50%) translateY(-8px) scaleY(0.92); }
          to   { opacity: 1; transform: translateX(-50%) translateY(0) scaleY(1); }
        }
        html, body { background: transparent !important; overflow: hidden; }
      `}</style>
    </div>
  );
}

function SmallButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button
      onClick={onClick}
      style={{
        padding: "4px 8px",
        borderRadius: 8,
        border: "1px solid var(--ds-color-line)",
        background: "var(--ds-color-hover)",
        color: "var(--ds-color-text)",
        fontSize: 11,
        cursor: "pointer",
      }}
    >
      {label}
    </button>
  );
}
