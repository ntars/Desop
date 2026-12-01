import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** 与后端 `platform::MissionItemView` + `thumb` 一一对应。 */
interface MissionWindow {
  hwnd: number;
  title: string;
  pid: number;
  exe: string;
  exe_name: string;
  minimized: boolean;
  icon: string | null;
  thumb: string | null;
}

interface TileDef {
  id: string;
  name: string;
  cells: number;
}

interface MissionConfig {
  enabled: boolean;
  snap_edge: number;
  snap_enabled: boolean;
  tile_gap: number;
  thumb_width: number;
  thumb_budget: number;
}

interface MissionState {
  windows: MissionWindow[];
  config: MissionConfig;
  tiles: TileDef[];
  open: boolean;
}

const EMPTY: MissionState = {
  windows: [],
  config: {
    enabled: true,
    snap_edge: 8,
    snap_enabled: true,
    tile_gap: 8,
    thumb_width: 360,
    thumb_budget: 12,
  },
  tiles: [],
  open: true,
};

const CARD_MIN = 244;

export default function Mission() {
  const [state, setState] = useState<MissionState>(EMPTY);
  const [selected, setSelected] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [layout, setLayout] = useState<string>("grid2x2");
  const [hint, setHint] = useState<string>("");
  const dragHwnd = useRef<number | null>(null);

  const refresh = useCallback(async () => {
    try {
      const s = await invoke<MissionState>("part_mission_refresh");
      setState(s);
      setSelected((prev) => prev.filter((h) => s.windows.some((w) => w.hwnd === h)));
    } catch (e) {
      setHint(`枚举窗口失败：${String(e)}`);
    }
  }, []);

  useEffect(() => {
    refresh();
    const un = listen<MissionState>("mission:state", (ev) => {
      setState(ev.payload);
    });
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        invoke("part_mission_close");
      }
      if (e.key === "r" && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        refresh();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      un.then((f) => f());
      window.removeEventListener("keydown", onKey);
    };
  }, [refresh]);

  const toggleSelect = (hwnd: number) => {
    setSelected((prev) =>
      prev.includes(hwnd) ? prev.filter((h) => h !== hwnd) : [...prev, hwnd],
    );
  };

  const activate = async (hwnd: number) => {
    await invoke("part_mission_activate", { hwnd });
  };

  const minimize = async (hwnd: number) => {
    const s = await invoke<MissionState>("part_mission_minimize", { hwnd });
    setState(s);
  };

  const kill = async (hwnd: number) => {
    const s = await invoke<MissionState>("part_mission_kill", { hwnd });
    setState(s);
    setSelected((prev) => prev.filter((h) => h !== hwnd));
  };

  const applyTiles = async (targets: number[], tileId: string) => {
    if (targets.length === 0) {
      setHint("先点选窗口（单击卡片右下角的勾）");
      return;
    }
    setBusy(true);
    try {
      const n = await invoke<number>("part_mission_tiles", {
        layout: tileId,
        hwnds: targets,
      });
      setHint(n > 0 ? `已摆放 ${n} 个窗口` : "摆放失败：可能是窗口已关闭");
      if (n > 0) setSelected([]);
    } finally {
      setBusy(false);
    }
  };

  const desktop = (prev: boolean) => invoke("part_mission_desktop", { prev });

  const ordered = useMemo(() => {
    // 选中的排前面，方便一次性看清单
    return [...state.windows].sort((a, b) => {
      const sa = selected.includes(a.hwnd) ? 0 : 1;
      const sb = selected.includes(b.hwnd) ? 0 : 1;
      return sa - sb || a.title.localeCompare(b.title);
    });
  }, [state.windows, selected]);

  return (
    <div
      style={S.root}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) invoke("part_mission_close");
      }}
    >
      <header style={S.header}>
        <div style={{ display: "flex", alignItems: "baseline", gap: 12 }}>
          <span style={{ fontSize: 19, fontWeight: 650, letterSpacing: 0.2 }}>调度中心</span>
          <span style={{ fontSize: 12, opacity: 0.55 }}>
            {state.windows.length} 个窗口 · 选中 {selected.length}
          </span>
          {hint && <span style={{ fontSize: 12, color: "var(--ds-color-accent)" }}>{hint}</span>}
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <button style={S.btn} onClick={() => desktop(true)} title="Ctrl+Alt+←">
            上一个桌面
          </button>
          <button style={S.btn} onClick={() => desktop(false)} title="Ctrl+Alt+→">
            下一个桌面
          </button>
          <button style={S.btn} onClick={refresh} title="Ctrl+R">
            刷新
          </button>
          <button style={{ ...S.btn, ...S.primary }} onClick={() => invoke("part_mission_close")}>
            关闭 Esc
          </button>
        </div>
      </header>

      <section style={S.grid}>
        {ordered.length === 0 && (
          <div style={{ opacity: 0.5, fontSize: 13, padding: 24 }}>
            没有可显示的窗口（或枚举被系统拒绝）
          </div>
        )}
        {ordered.map((w) => {
          const on = selected.includes(w.hwnd);
          return (
            <article
              key={w.hwnd}
              style={{ ...S.card, ...(on ? S.cardOn : null) }}
              draggable
              onDragStart={() => {
                dragHwnd.current = w.hwnd;
              }}
              onClick={(e) => {
                // Ctrl/⌘ 点选；普通单击直接激活（macOS 调度中心的手感）
                if (e.ctrlKey || e.metaKey) toggleSelect(w.hwnd);
                else activate(w.hwnd);
              }}
              title={`${w.exe}\nPID ${w.pid}`}
            >
              <div style={S.thumbBox}>
                {w.thumb ? (
                  <img src={w.thumb} alt="" style={S.thumb} draggable={false} />
                ) : (
                  <div style={S.thumbFallback}>
                    {w.icon ? (
                      <img src={w.icon} alt="" width={48} height={48} draggable={false} />
                    ) : (
                      <span style={{ fontSize: 30, opacity: 0.35 }}>▢</span>
                    )}
                    {w.minimized && <span style={S.minTag}>已最小化</span>}
                  </div>
                )}
                <div style={S.cardActions} onClick={(e) => e.stopPropagation()}>
                  <button style={S.iconBtn} onClick={() => minimize(w.hwnd)} title="最小化">
                    —
                  </button>
                  <button style={S.iconBtn} onClick={() => kill(w.hwnd)} title="关闭窗口">
                    ×
                  </button>
                  <button
                    style={{ ...S.iconBtn, ...(on ? S.iconBtnOn : null) }}
                    onClick={() => toggleSelect(w.hwnd)}
                    title="选中（参与布局）"
                  >
                    ✓
                  </button>
                </div>
              </div>
              <div style={S.cardMeta}>
                {w.icon && <img src={w.icon} alt="" width={16} height={16} draggable={false} />}
                <div style={{ minWidth: 0 }}>
                  <div style={S.title}>{w.title || "(无标题)"}</div>
                  <div style={S.sub}>
                    {w.exe_name}
                    {w.minimized ? " · 最小化" : ""}
                  </div>
                </div>
              </div>
            </article>
          );
        })}
      </section>

      <footer style={S.footer}>
        <span style={{ fontSize: 12, opacity: 0.55, marginRight: 4 }}>布局</span>
        {state.tiles.map((t) => (
          <button
            key={t.id}
            style={{ ...S.tileBtn, ...(layout === t.id ? S.tileBtnOn : null) }}
            onClick={() => setLayout(t.id)}
            onDragOver={(e) => e.preventDefault()}
            onDrop={(e) => {
              e.preventDefault();
              const h = dragHwnd.current;
              dragHwnd.current = null;
              if (h != null) {
                const targets = selected.includes(h) ? selected : [h];
                setLayout(t.id);
                applyTiles(targets, t.id);
              }
            }}
            title={`${t.cells} 格（可把卡片直接拖到按钮上）`}
          >
            {t.name}
          </button>
        ))}
        <div style={{ flex: 1 }} />
        <span style={{ fontSize: 12, opacity: 0.45 }}>
          吸附 {state.config.snap_enabled ? `开（${state.config.snap_edge}px）` : "关"} · 缝隙{" "}
          {state.config.tile_gap}px
        </span>
        <button
          style={{ ...S.btn, ...S.primary, opacity: busy ? 0.6 : 1 }}
          disabled={busy}
          onClick={() => applyTiles(selected, layout)}
        >
          应用布局
        </button>
      </footer>
    </div>
  );
}

const S: Record<string, React.CSSProperties> = {
  root: {
    position: "fixed",
    inset: 0,
    display: "flex",
    flexDirection: "column",
    background: "var(--ds-color-bg-alpha)",
    backdropFilter: "blur(28px) saturate(140%)",
    color: "var(--ds-color-text)",
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif",
    userSelect: "none",
    padding: "18px 22px 16px",
    boxSizing: "border-box",
  },
  header: {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    marginBottom: 14,
  },
  grid: {
    flex: 1,
    overflowY: "auto",
    display: "grid",
    gridTemplateColumns: `repeat(auto-fill, minmax(${CARD_MIN}px, 1fr))`,
    gap: 14,
    alignContent: "start",
    paddingRight: 4,
  },
  card: {
    borderRadius: 14,
    background: "var(--ds-color-hover)",
    border: "1px solid var(--ds-color-hover)",
    overflow: "hidden",
    cursor: "pointer",
    transition: "transform 120ms ease, border-color 120ms ease, background 120ms ease",
  },
  cardOn: {
    borderColor: "var(--ds-color-active)",
    background: "var(--ds-color-active)",
    boxShadow: "0 0 0 1px var(--ds-color-active) inset",
  },
  thumbBox: {
    position: "relative",
    aspectRatio: "16 / 10",
    background: "color-mix(in srgb, var(--ds-color-bg) 42%, transparent)",
    display: "grid",
    placeItems: "center",
    overflow: "hidden",
  },
  thumb: { width: "100%", height: "100%", objectFit: "cover", display: "block" },
  thumbFallback: { display: "grid", placeItems: "center", gap: 6 },
  minTag: { fontSize: 11, opacity: 0.5 },
  cardActions: {
    position: "absolute",
    top: 6,
    right: 6,
    display: "flex",
    gap: 4,
    opacity: 0.9,
  },
  iconBtn: {
    width: 24,
    height: 24,
    borderRadius: 7,
    border: "1px solid var(--ds-color-line)",
    background: "var(--ds-color-bg-alpha)",
    color: "var(--ds-color-text)",
    fontSize: 13,
    lineHeight: 1,
    cursor: "pointer",
  },
  iconBtnOn: { background: "var(--ds-color-accent)", borderColor: "var(--ds-color-accent)", color: "var(--ds-color-on-accent)" },
  cardMeta: {
    display: "flex",
    alignItems: "center",
    gap: 8,
    padding: "8px 10px 10px",
  },
  title: {
    fontSize: 13,
    fontWeight: 550,
    whiteSpace: "nowrap",
    overflow: "hidden",
    textOverflow: "ellipsis",
  },
  sub: { fontSize: 11, opacity: 0.5, marginTop: 2 },
  footer: {
    display: "flex",
    alignItems: "center",
    gap: 8,
    paddingTop: 14,
    borderTop: "1px solid var(--ds-color-hover)",
    marginTop: 14,
  },
  btn: {
    padding: "6px 12px",
    borderRadius: 9,
    border: "1px solid var(--ds-color-line)",
    background: "var(--ds-color-hover)",
    color: "var(--ds-color-text)",
    fontSize: 12.5,
    cursor: "pointer",
  },
  primary: { background: "var(--ds-color-accent)", borderColor: "var(--ds-color-accent)", color: "var(--ds-color-on-accent)" },
  tileBtn: {
    padding: "6px 11px",
    borderRadius: 9,
    border: "1px solid var(--ds-color-line)",
    background: "var(--ds-color-hover)",
    color: "var(--ds-color-text)",
    fontSize: 12,
    cursor: "pointer",
  },
  tileBtnOn: { background: "var(--ds-color-active)", borderColor: "var(--ds-color-accent)" },
};
