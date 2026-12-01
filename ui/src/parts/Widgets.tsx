import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

/**
 * 桌面小组件（M3-T-M3-08..13）。
 *
 * 单个全屏透明窗口承载所有组件，后端用 `SetWindowRgn` 把命中区域裁成组件并集，
 * 因此这里可以自由绝对定位，而不会挡住桌面图标。
 *
 * 拖动：pointerdown 记录偏移 → pointermove 更新本地坐标（吸附网格）→ pointerup 落盘。
 * 每次布局变化都把各组件的矩形上报给 `part_widgets_region`。
 */

const GRID = 16;

type SizeName = "small" | "medium" | "large" | "custom";

interface Placement {
  id: string;
  kind: string;
  page: number;
  x: number;
  y: number;
  size: SizeName;
  width: number;
  height: number;
  style: string;
  data_source: string;
  config: unknown;
}

interface WidgetsState {
  grid: number;
  page: number;
  page_count: number;
  placements: Placement[];
  current: Placement[];
}

interface Stats {
  cpu: number;
  mem: number;
  memUsedMb: number;
  memTotalMb: number;
  disk: number;
  diskFreeGb: number;
  battery: number | null;
  time: string;
}

const KINDS: { kind: string; label: string }[] = [
  { kind: "clock_analog", label: "时钟 · 指针" },
  { kind: "clock_digital", label: "时钟 · 数字" },
  { kind: "clock_flip", label: "时钟 · 翻牌" },
  { kind: "world_clock", label: "世界时钟" },
  { kind: "calendar", label: "日历" },
  { kind: "reminder", label: "提醒" },
  { kind: "notes", label: "备忘录" },
  { kind: "battery", label: "电池" },
  { kind: "monitor", label: "系统监控" },
  { kind: "photos", label: "照片" },
  { kind: "shortcuts", label: "快捷指令" },
];

const CARD: React.CSSProperties = {
  borderRadius: 20,
  background: "var(--ds-color-bg-alpha)",
  backdropFilter: "blur(28px) saturate(180%)",
  border: "1px solid var(--ds-color-line)",
  boxShadow: "var(--ds-shadow)",
  color: "var(--ds-color-text)",
  overflow: "hidden",
  width: "100%",
  height: "100%",
  boxSizing: "border-box",
  userSelect: "none",
};

function pad(n: number) {
  return n < 10 ? `0${n}` : `${n}`;
}

function useNow(intervalMs = 1000) {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), intervalMs);
    return () => window.clearInterval(id);
  }, [intervalMs]);
  return now;
}

function AnalogClock({ now }: { now: Date }) {
  const s = now.getSeconds() + now.getMilliseconds() / 1000;
  const m = now.getMinutes() + s / 60;
  const h = (now.getHours() % 12) + m / 60;
  const hand = (deg: number, len: number, w: number, color: string) => (
    <line
      x1={100}
      y1={100}
      x2={100 + len * Math.sin((deg * Math.PI) / 180)}
      y2={100 - len * Math.cos((deg * Math.PI) / 180)}
      stroke={color}
      strokeWidth={w}
      strokeLinecap="round"
    />
  );
  return (
    <svg viewBox="0 0 200 200" style={{ width: "100%", height: "100%" }}>
      <circle cx={100} cy={100} r={92} fill="var(--ds-color-hover)" />
      {Array.from({ length: 12 }).map((_, i) => (
        <circle
          key={i}
          cx={100 + 78 * Math.sin((i * 30 * Math.PI) / 180)}
          cy={100 - 78 * Math.cos((i * 30 * Math.PI) / 180)}
          r={i % 3 === 0 ? 3 : 1.6}
          fill="var(--ds-color-text-muted)"
        />
      ))}
      {hand((h * 360) / 12, 46, 5, "var(--ds-color-text)")}
      {hand((m * 360) / 60, 68, 3.4, "var(--ds-color-text)")}
      {hand((s * 360) / 60, 76, 1.6, "var(--ds-color-danger)")}
      <circle cx={100} cy={100} r={4} fill="var(--ds-color-danger)" />
    </svg>
  );
}

function FlipClock({ now }: { now: Date }) {
  const cell = (v: string) => (
    <div
      style={{
        flex: 1,
        borderRadius: 12,
        background: "linear-gradient(180deg,var(--ds-color-line),var(--ds-color-hover))",
        border: "1px solid var(--ds-color-line)",
        display: "grid",
        placeItems: "center",
        fontSize: "min(15vh,3.2rem)",
        fontWeight: 700,
        fontVariantNumeric: "tabular-nums",
        letterSpacing: 2,
      }}
    >
      {v}
    </div>
  );
  return (
    <div style={{ display: "flex", gap: 6, padding: 12, height: "100%", boxSizing: "border-box" }}>
      {cell(pad(now.getHours()))}
      <div style={{ alignSelf: "center", opacity: 0.4 }}>:</div>
      {cell(pad(now.getMinutes()))}
    </div>
  );
}

function DigitalClock({ now, style }: { now: Date; style: string }) {
  return (
    <div
      style={{
        height: "100%",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 2,
        fontVariantNumeric: "tabular-nums",
      }}
    >
      <div
        style={{
          fontSize: style === "compact" ? "1.6rem" : "2.6rem",
          fontWeight: 300,
          letterSpacing: 1,
        }}
      >
        {pad(now.getHours())}:{pad(now.getMinutes())}
      </div>
      <div style={{ fontSize: 11, opacity: 0.6 }}>
        {now.getMonth() + 1}月{now.getDate()}日 周{"日一二三四五六"[now.getDay()]}
      </div>
    </div>
  );
}

function WorldClock({ zone }: { zone: string }) {
  const now = useNow(1000);
  let text = "--:--";
  let label = zone || "Asia/Tokyo";
  try {
    text = new Intl.DateTimeFormat("zh-CN", {
      timeZone: zone || "Asia/Tokyo",
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    }).format(now);
  } catch {
    label = `${zone}（时区无效）`;
  }
  return (
    <div
      style={{
        height: "100%",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 4,
      }}
    >
      <div style={{ fontSize: "1.9rem", fontWeight: 300, fontVariantNumeric: "tabular-nums" }}>
        {text}
      </div>
      <div style={{ fontSize: 11, opacity: 0.6 }}>{label}</div>
    </div>
  );
}

function Calendar({ now }: { now: Date }) {
  const y = now.getFullYear();
  const mo = now.getMonth();
  const first = new Date(y, mo, 1).getDay();
  const days = new Date(y, mo + 1, 0).getDate();
  const cells: (number | null)[] = [
    ...Array.from({ length: first }, () => null),
    ...Array.from({ length: days }, (_, i) => i + 1),
  ];
  return (
    <div style={{ padding: 12, height: "100%", boxSizing: "border-box", fontSize: 11 }}>
      <div style={{ fontWeight: 600, marginBottom: 6 }}>
        {y} 年 {mo + 1} 月
      </div>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(7,1fr)", gap: 2 }}>
        {"日一二三四五六".split("").map((d) => (
          <div key={d} style={{ textAlign: "center", opacity: 0.45 }}>
            {d}
          </div>
        ))}
        {cells.map((d, i) => (
          <div
            key={i}
            style={{
              textAlign: "center",
              padding: "2px 0",
              borderRadius: 6,
              background: d === now.getDate() ? "var(--ds-color-accent)" : "transparent",
              color: d === now.getDate() ? "var(--ds-color-on-accent)" : undefined,
              opacity: d ? 0.92 : 0,
            }}
          >
            {d ?? "."}
          </div>
        ))}
      </div>
    </div>
  );
}

interface TodoItem {
  text: string;
  done: boolean;
}

function readItems(config: unknown): TodoItem[] {
  if (Array.isArray(config)) {
    return config
      .filter((i): i is TodoItem => !!i && typeof (i as TodoItem).text === "string")
      .map((i) => ({ text: i.text, done: !!i.done }));
  }
  return [];
}

function Reminder({
  items,
  onToggle,
}: {
  items: TodoItem[];
  onToggle: (index: number) => void;
}) {
  return (
    <div style={{ padding: 12, height: "100%", boxSizing: "border-box", overflow: "auto", fontSize: 12 }}>
      <div style={{ fontWeight: 600, marginBottom: 6, opacity: 0.9 }}>提醒</div>
      {items.length === 0 && <div style={{ opacity: 0.45 }}>右键添加事项</div>}
      {items.map((it, i) => (
        <div
          key={i}
          onClick={() => onToggle(i)}
          style={{ display: "flex", gap: 6, padding: "2px 0", opacity: it.done ? 0.45 : 1 }}
        >
          <span style={{ width: 12 }}>{it.done ? "☑" : "☐"}</span>
          <span style={{ textDecoration: it.done ? "line-through" : undefined }}>{it.text}</span>
        </div>
      ))}
    </div>
  );
}

function Notes({ text }: { text: string }) {
  return (
    <div style={{ padding: 12, height: "100%", boxSizing: "border-box", overflow: "auto", fontSize: 12 }}>
      <div style={{ fontWeight: 600, marginBottom: 6 }}>备忘录</div>
      <div style={{ whiteSpace: "pre-wrap", opacity: 0.85, lineHeight: 1.5 }}>
        {text || "右键编辑内容"}
      </div>
    </div>
  );
}

function BatteryWidget() {
  const [stats, setStats] = useState<Stats | null>(null);
  useEffect(() => {
    const load = () =>
      invoke<string>("part_widgets_stats")
        .then((raw) => setStats(JSON.parse(raw) as Stats))
        .catch(() => {});
    load();
    const id = window.setInterval(load, 2000);
    return () => window.clearInterval(id);
  }, []);
  const pct = stats?.battery ?? null;
  return (
    <div
      style={{
        height: "100%",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 4,
      }}
    >
      <div style={{ fontSize: "2rem", fontWeight: 300 }}>
        {pct === null ? "—" : pct < 0 ? "⌁" : `${pct}%`}
      </div>
      <div style={{ fontSize: 11, opacity: 0.6 }}>电池</div>
    </div>
  );
}

function bar(label: string, value: number, extra?: string) {
  const v = Math.max(0, Math.min(100, value || 0));
  return (
    <div key={label} style={{ marginBottom: 8 }}>
      <div style={{ display: "flex", justifyContent: "space-between", fontSize: 11, opacity: 0.85 }}>
        <span>{label}</span>
        <span style={{ fontVariantNumeric: "tabular-nums" }}>
          {v.toFixed(0)}%{extra ? ` · ${extra}` : ""}
        </span>
      </div>
      <div style={{ height: 5, borderRadius: 3, background: "var(--ds-color-line)", marginTop: 3 }}>
        <div
          style={{
            width: `${v}%`,
            height: "100%",
            borderRadius: 3,
            background: v > 85 ? "var(--ds-color-danger)" : v > 60 ? "var(--ds-color-warn)" : "var(--ds-color-ok)",
            transition: "width 400ms ease",
          }}
        />
      </div>
    </div>
  );
}

function Monitor() {
  const [stats, setStats] = useState<Stats | null>(null);
  useEffect(() => {
    const load = () =>
      invoke<string>("part_widgets_stats")
        .then((raw) => setStats(JSON.parse(raw) as Stats))
        .catch(() => {});
    load();
    const id = window.setInterval(load, 2000);
    return () => window.clearInterval(id);
  }, []);
  return (
    <div style={{ padding: 14, height: "100%", boxSizing: "border-box" }}>
      <div style={{ fontWeight: 600, marginBottom: 8, fontSize: 12 }}>系统监控</div>
      {bar("CPU", stats?.cpu ?? 0)}
      {bar("内存", stats?.mem ?? 0, stats ? `${(stats.memUsedMb / 1024).toFixed(1)}G` : "")}
      {bar("磁盘", stats?.disk ?? 0, stats ? `剩 ${stats.diskFreeGb.toFixed(0)}G` : "")}
    </div>
  );
}

function Photos({ dir }: { dir: string }) {
  const [shots, setShots] = useState<string[]>([]);
  const [err, setErr] = useState("");
  useEffect(() => {
    if (!dir) {
      setShots([]);
      setErr("");
      return;
    }
    invoke<string>("part_widgets_photos", { dir })
      .then((raw) => {
        setShots(JSON.parse(raw) as string[]);
        setErr("");
      })
      .catch((e) => setErr(String(e)));
  }, [dir]);

  if (err) {
    return (
      <div style={{ padding: 14, fontSize: 11, opacity: 0.7, height: "100%", boxSizing: "border-box" }}>
        照片来源不可用
        <div style={{ opacity: 0.6, marginTop: 4 }}>{err}</div>
      </div>
    );
  }
  if (shots.length === 0) {
    return (
      <div
        style={{
          height: "100%",
          display: "grid",
          placeItems: "center",
          fontSize: 11,
          opacity: 0.5,
          background: "linear-gradient(135deg,var(--ds-color-surface),var(--ds-color-surface-2))",
        }}
      >
        {dir ? "目录里没有图片" : "右键设置图片目录"}
      </div>
    );
  }
  return (
    <div
      style={{
        display: "grid",
        gridTemplateColumns: shots.length === 1 ? "1fr" : "repeat(2,1fr)",
        gap: 3,
        height: "100%",
        padding: 3,
        boxSizing: "border-box",
      }}
    >
      {shots.slice(0, 4).map((src, i) => (
        <img
          key={i}
          src={src}
          alt=""
          draggable={false}
          style={{ width: "100%", height: "100%", objectFit: "cover", borderRadius: 10 }}
        />
      ))}
    </div>
  );
}

interface Shortcut {
  label: string;
  path: string;
}

function Shortcuts({
  config,
  onRun,
}: {
  config: unknown;
  onRun: (path: string) => void;
}) {
  const list: Shortcut[] = Array.isArray(config)
    ? (config as Shortcut[]).filter((s) => s && typeof s.path === "string")
    : [];
  return (
    <div style={{ padding: 10, height: "100%", boxSizing: "border-box", overflow: "auto" }}>
      <div style={{ fontWeight: 600, marginBottom: 6, fontSize: 12 }}>快捷指令</div>
      <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
        {list.map((s, i) => (
          <button
            key={i}
            onClick={() => onRun(s.path)}
            style={{
              padding: "5px 10px",
              borderRadius: 8,
              border: "1px solid var(--ds-color-line)",
              background: "var(--ds-color-hover)",
              color: "var(--ds-color-text)",
              fontSize: 11,
              cursor: "default",
            }}
          >
            {s.label || s.path.split(/[\\/]/).pop()}
          </button>
        ))}
        {list.length === 0 && (
          <div style={{ fontSize: 11, opacity: 0.45 }}>右键添加程序路径</div>
        )}
      </div>
    </div>
  );
}

function WidgetBody({
  p,
  onToggleTodo,
  onRun,
}: {
  p: Placement;
  onToggleTodo: (index: number) => void;
  onRun: (path: string) => void;
}) {
  const now = useNow(p.kind.startsWith("clock") ? 1000 : 30000);
  switch (p.kind) {
    case "clock_analog":
      return <AnalogClock now={now} />;
    case "clock_digital":
      return <DigitalClock now={now} style={p.style} />;
    case "clock_flip":
      return <FlipClock now={now} />;
    case "world_clock":
      return <WorldClock zone={p.data_source} />;
    case "calendar":
      return <Calendar now={now} />;
    case "reminder":
      return <Reminder items={readItems(p.config)} onToggle={onToggleTodo} />;
    case "notes":
      return <Notes text={readText(p.config)} />;
    case "battery":
      return <BatteryWidget />;
    case "monitor":
      return <Monitor />;
    case "photos":
      return <Photos dir={p.data_source} />;
    case "shortcuts":
      return <Shortcuts config={p.config} onRun={onRun} />;
    default:
      return (
        <div style={{ display: "grid", placeItems: "center", height: "100%", fontSize: 12 }}>
          未知组件 {p.kind}
        </div>
      );
  }
}

function readText(config: unknown): string {
  if (typeof config === "string") return config;
  if (config && typeof config === "object" && "text" in config) {
    const t = (config as { text?: unknown }).text;
    return typeof t === "string" ? t : "";
  }
  return "";
}

const SIZES: SizeName[] = ["small", "medium", "large", "custom"];

/** 需要「数据源」的组件：时区 / 图片目录 / 程序路径（T-M3-10）。 */
const SOURCE_HINT: Record<string, string> = {
  world_clock: "时区，如 Asia/Tokyo",
  photos: "图片目录，如 C:\\Users\\me\\Pictures",
  shortcuts: "程序路径（右键快捷指令可继续添加）",
};

export default function Widgets() {
  const [state, setState] = useState<WidgetsState | null>(null);
  const [drag, setDrag] = useState<{ id: string; dx: number; dy: number; x: number; y: number } | null>(
    null,
  );
  const [menu, setMenu] = useState<{ id: string; x: number; y: number } | null>(null);
  const [editing, setEditing] = useState<{
    id: string;
    field: "data_source" | "style";
    value: string;
  } | null>(null);
  const [addOpen, setAddOpen] = useState<{ x: number; y: number } | null>(null);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const itemRefs = useRef<Record<string, HTMLDivElement | null>>({});

  const load = useCallback(async () => {
    try {
      const raw = await invoke<string>("part_widgets_state");
      setState(JSON.parse(raw) as WidgetsState);
    } catch {
      /* 后端未就绪 */
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  /** 把每个组件的屏幕矩形上报给后端，用于 SetWindowRgn 裁剪点击区域。 */
  const reportRegion = useCallback(() => {
    const rects: number[][] = [];
    for (const el of Object.values(itemRefs.current)) {
      if (!el) continue;
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        rects.push([Math.round(r.left), Math.round(r.top), Math.round(r.width), Math.round(r.height)]);
      }
    }
    void invoke("part_widgets_region", { rects }).catch(() => {});
  }, []);

  useEffect(() => {
    const id = window.setTimeout(reportRegion, 60);
    window.addEventListener("resize", reportRegion);
    return () => {
      window.clearTimeout(id);
      window.removeEventListener("resize", reportRegion);
    };
  }, [state, reportRegion]);

  const snap = (v: number) => Math.round(v / GRID) * GRID;

  const onPointerDown = (e: React.PointerEvent, p: Placement) => {
    if (e.button !== 0) return;
    (e.target as HTMLElement).setPointerCapture?.(e.pointerId);
    setDrag({ id: p.id, dx: e.clientX - p.x, dy: e.clientY - p.y, x: p.x, y: p.y });
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!drag) return;
    setDrag({
      ...drag,
      x: snap(e.clientX - drag.dx),
      y: snap(e.clientY - drag.dy),
    });
  };

  const onPointerUp = async () => {
    if (!drag || !state) return;
    const { id, x, y } = drag;
    setDrag(null);
    // 乐观更新：先动 UI，再落盘（后端会再夹一次边界）
    setState({
      ...state,
      current: state.current.map((p) => (p.id === id ? { ...p, x, y } : p)),
    });
    try {
      const raw = await invoke<string>("part_widgets_move", { id, x, y });
      setState(JSON.parse(raw) as WidgetsState);
    } catch {
      void load();
    }
  };

  const patchConfig = async (id: string, cfg: unknown) => {
    try {
      const raw = await invoke<string>("part_widgets_config", {
        id,
        config: JSON.stringify(cfg),
      });
      setState(JSON.parse(raw) as WidgetsState);
    } catch {
      /* 忽略 */
    }
  };

  const onToggleTodo = (p: Placement, index: number) => {
    const items = readItems(p.config);
    if (!items[index]) return;
    items[index] = { ...items[index], done: !items[index].done };
    void patchConfig(p.id, items);
  };

  const changeSize = async (id: string, size: SizeName) => {
    setMenu(null);
    try {
      const raw = await invoke<string>("part_widgets_resize", { id, size });
      setState(JSON.parse(raw) as WidgetsState);
    } catch {
      /* 忽略 */
    }
  };

  // T-M3-10：样式与数据源都落到 part_widgets_config（后端三个参数都可选）。
  const saveField = async () => {
    if (!editing) return;
    const key = editing.field === "data_source" ? "dataSource" : "style";
    try {
      const raw = await invoke<string>("part_widgets_config", {
        id: editing.id,
        [key]: editing.value,
      });
      setState(JSON.parse(raw) as WidgetsState);
    } catch {
      /* 忽略 */
    }
    setEditing(null);
    setMenu(null);
  };

  const remove = async (id: string) => {
    setMenu(null);
    try {
      const raw = await invoke<string>("part_widgets_remove", { id });
      setState(JSON.parse(raw) as WidgetsState);
    } catch {
      /* 忽略 */
    }
  };

  const add = async (kind: string) => {
    setAddOpen(null);
    try {
      const raw = await invoke<string>("part_widgets_add", { kind });
      setState(JSON.parse(raw) as WidgetsState);
    } catch {
      /* 忽略 */
    }
  };

  const setPage = async (page: number) => {
    try {
      const raw = await invoke<string>("part_widgets_page", { page });
      setState(JSON.parse(raw) as WidgetsState);
    } catch {
      /* 忽略 */
    }
  };

  const run = (path: string) => {
    void invoke("part_widgets_run", { path }).catch(() => {});
  };

  const pages = useMemo(() => (state ? state.page_count : 1), [state]);

  if (!state) return null;

  return (
    <div
      ref={rootRef}
      data-part="widgets"
      onPointerMove={onPointerMove}
      onPointerUp={() => void onPointerUp()}
      onContextMenu={(e) => {
        e.preventDefault();
        if (e.target === rootRef.current) setAddOpen({ x: e.clientX, y: e.clientY });
        else setMenu({ id: "", x: e.clientX, y: e.clientY });
      }}
      onWheel={(e) => {
        if (e.target !== rootRef.current) return;
        if (e.deltaX > 20 || e.deltaY > 20) void setPage(Math.min(pages - 1, state.page + 1));
        if (e.deltaX < -20 || e.deltaY < -20) void setPage(Math.max(0, state.page - 1));
      }}
      style={{ position: "fixed", inset: 0, overflow: "hidden", background: "transparent" }}
    >
      {state.current.map((p) => {
        const live = drag && drag.id === p.id ? { ...p, x: drag.x, y: drag.y } : p;
        return (
          <div
            key={p.id}
            ref={(el) => {
              itemRefs.current[p.id] = el;
            }}
            data-widget={p.kind}
            data-widget-id={p.id}
            onPointerDown={(e) => onPointerDown(e, p)}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              setMenu({ id: p.id, x: e.clientX, y: e.clientY });
            }}
            style={{
              position: "absolute",
              left: live.x,
              top: live.y,
              width: live.width,
              height: live.height,
              transform: drag && drag.id === p.id ? "scale(1.02)" : undefined,
              transition: drag && drag.id === p.id ? "none" : "left 120ms ease, top 120ms ease",
              cursor: drag && drag.id === p.id ? "grabbing" : "default",
            }}
          >
            <div style={CARD}>
              <WidgetBody
                p={p}
                onToggleTodo={(i) => onToggleTodo(p, i)}
                onRun={run}
              />
            </div>
          </div>
        );
      })}

      {/* 分页指示（T-M3-12）：只有一页时隐藏 */}
      {pages > 1 && (
        <div
          style={{
            position: "absolute",
            bottom: 118,
            left: 0,
            right: 0,
            display: "flex",
            justifyContent: "center",
            gap: 6,
          }}
        >
          {Array.from({ length: pages }).map((_, i) => (
            <div
              key={i}
              onClick={() => void setPage(i)}
              style={{
                width: 7,
                height: 7,
                borderRadius: 4,
                background: i === state.page ? "var(--ds-color-hover)" : "var(--ds-color-hover)",
              }}
            />
          ))}
        </div>
      )}

      {addOpen && (
        <div
          style={{
            position: "absolute",
            left: Math.min(addOpen.x, window.innerWidth - 200),
            top: Math.min(addOpen.y, window.innerHeight - 340),
            width: 190,
            padding: "6px 0",
            borderRadius: 10,
            background: "var(--ds-color-bg-alpha)",
            border: "1px solid var(--ds-color-line)",
            boxShadow: "var(--ds-shadow)",
            fontSize: 13,
            zIndex: 60,
          }}
        >
          <div style={{ padding: "2px 14px 6px", opacity: 0.55, fontSize: 11 }}>添加小组件</div>
          {KINDS.map((k) => (
            <div
              key={k.kind}
              data-add={k.kind}
              onClick={() => void add(k.kind)}
              style={{ padding: "5px 14px", cursor: "default" }}
            >
              {k.label}
            </div>
          ))}
        </div>
      )}

      {menu && menu.id && (
        <div
          style={{
            position: "absolute",
            left: Math.min(menu.x, window.innerWidth - 190),
            top: Math.min(menu.y, window.innerHeight - 200),
            width: 180,
            padding: "6px 0",
            borderRadius: 10,
            background: "var(--ds-color-bg-alpha)",
            border: "1px solid var(--ds-color-line)",
            boxShadow: "var(--ds-shadow)",
            fontSize: 13,
            zIndex: 60,
          }}
        >
          <div style={{ padding: "2px 14px 6px", opacity: 0.55, fontSize: 11 }}>尺寸</div>
          {SIZES.map((s) => (
            <div
              key={s}
              onClick={() => void changeSize(menu.id, s)}
              style={{ padding: "4px 14px", cursor: "default" }}
            >
              {s === "small" ? "小" : s === "medium" ? "中" : s === "large" ? "大" : "自定义"}
            </div>
          ))}
          {(() => {
            const target = state.current.find((p) => p.id === menu.id);
            if (!target) return null;
            const hint = SOURCE_HINT[target.kind];
            return (
              <>
                {hint && (
                  <div
                    onClick={() =>
                      setEditing({
                        id: target.id,
                        field: "data_source",
                        value: target.data_source,
                      })
                    }
                    style={{ padding: "4px 14px", cursor: "default" }}
                  >
                    数据源…
                  </div>
                )}
                <div
                  onClick={() =>
                    setEditing({ id: target.id, field: "style", value: target.style })
                  }
                  style={{ padding: "4px 14px", cursor: "default" }}
                >
                  样式…
                </div>
                {editing && editing.id === target.id && (
                  <div style={{ padding: "4px 12px" }}>
                    <input
                      autoFocus
                      value={editing.value}
                      placeholder={hint ?? "样式名，如 compact"}
                      onChange={(e) => setEditing({ ...editing, value: e.target.value })}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") void saveField();
                        if (e.key === "Escape") setEditing(null);
                      }}
                      style={{
                        width: "100%",
                        boxSizing: "border-box",
                        padding: "4px 6px",
                        borderRadius: 6,
                        border: "1px solid var(--ds-color-line)",
                        background: "var(--ds-color-hover)",
                        color: "var(--ds-color-text)",
                        fontSize: 12,
                        outline: "none",
                      }}
                    />
                  </div>
                )}
              </>
            );
          })()}
          <div style={{ height: 1, background: "var(--ds-color-line)", margin: "6px 0" }} />
          <div
            onClick={() => void remove(menu.id)}
            style={{ padding: "4px 14px", cursor: "default", color: "var(--ds-color-danger)" }}
          >
            移除
          </div>
        </div>
      )}
    </div>
  );
}
