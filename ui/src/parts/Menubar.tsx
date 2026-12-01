import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/**
 * 顶部菜单栏（M3-T-M3-01/02/03/04/05）。
 *
 * 布局：左侧 `◆ Desop | 前台应用名 | 应用菜单（文件 编辑 …）`，右侧五个状态项。
 * 数据：状态项 1s 拉一次（时间要秒级），前台变化同时有事件推送（`menubar:foreground`）。
 */

interface MenuView {
  label: string;
  id: number;
  children: MenuView[];
}

interface AppView {
  process: string;
  title: string;
  menus: MenuView[];
}

interface StatusView {
  time: string;
  date: string;
  battery: string;
  battery_percent: number | null;
  battery_charging: boolean;
  volume: string;
  network: string;
  ime: string;
}

interface StatusItem {
  id: string;
  kind: string;
  visible: boolean;
}

interface MenubarState {
  height: number;
  show_app_name: boolean;
  show_menus: boolean;
  hide_taskbar: boolean;
  status_items: StatusItem[];
  status: StatusView;
  app: AppView;
}

const KIND_LABEL: Record<string, string> = {
  time: "时间",
  battery: "电池",
  volume: "音量",
  network: "网络",
  ime: "输入法",
};

function statusText(kind: string, s: StatusView): string {
  switch (kind) {
    case "time":
      return s.time;
    case "battery":
      return s.battery;
    case "volume":
      return s.volume;
    case "network":
      return s.network;
    case "ime":
      return s.ime;
    default:
      return "";
  }
}

function statusIcon(kind: string, s: StatusView): string {
  switch (kind) {
    case "battery":
      if (s.battery_percent === null) return "▭";
      if (s.battery_charging) return "⚡";
      return s.battery_percent > 60 ? "▮" : s.battery_percent > 20 ? "▯" : "▫";
    case "volume":
      return s.volume === "静音" ? "🔇" : "🔊";
    case "network":
      return s.network === "已连接" ? "◉" : "○";
    case "ime":
      return "文";
    default:
      return "";
  }
}

/** 应用菜单：一级项点开显示下拉，二级项直接列出标签（M3 只做展示，不回调应用）。 */
function AppMenus({ menus }: { menus: MenuView[] }) {
  const [open, setOpen] = useState<number | null>(null);
  const ref = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const away = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(null);
    };
    window.addEventListener("mousedown", away);
    return () => window.removeEventListener("mousedown", away);
  }, []);

  if (menus.length === 0) return null;

  return (
    <div ref={ref} style={{ display: "flex", alignItems: "center", gap: 2, marginLeft: 10 }}>
      {menus.map((m, i) => (
        <div key={`${m.id}-${i}`} style={{ position: "relative" }}>
          <button
            data-menu={m.label}
            onMouseDown={(e) => {
              e.preventDefault();
              setOpen(open === i ? null : i);
            }}
            onMouseEnter={() => {
              if (open !== null) setOpen(i);
            }}
            style={{
              background: open === i ? "var(--ds-color-line)" : "transparent",
              border: "none",
              borderRadius: 4,
              color: "inherit",
              font: "inherit",
              padding: "1px 7px",
              cursor: "default",
            }}
          >
            {m.label}
          </button>
          {open === i && m.children.length > 0 && (
            <div
              style={{
                position: "absolute",
                top: "100%",
                left: 0,
                marginTop: 2,
                minWidth: 160,
                padding: "4px 0",
                borderRadius: 8,
                background: "var(--ds-color-bg-alpha)",
                border: "1px solid var(--ds-color-line)",
                boxShadow: "var(--ds-shadow)",
                zIndex: 20,
              }}
            >
              {m.children.map((c, j) => (
                <div
                  key={`${c.id}-${j}`}
                  style={{
                    padding: "4px 14px",
                    fontSize: 13,
                    whiteSpace: "nowrap",
                    color: c.label ? "var(--ds-color-text)" : "transparent",
                    borderTop: c.label === "" ? "1px solid var(--ds-color-line)" : undefined,
                    marginTop: c.label === "" ? 3 : 0,
                  }}
                >
                  {c.label || "\u00a0"}
                </div>
              ))}
            </div>
          )}
        </div>
      ))}
    </div>
  );
}

/** 右键菜单：勾选五项状态项 + 隐藏/恢复任务栏（T-M3-05 / T-M3-06 的恢复入口之一）。 */
function BarMenu({
  items,
  close,
  onToggle,
  onReorder,
  onTaskbar,
}: {
  items: StatusItem[];
  close: () => void;
  onToggle: (kind: string) => void;
  onReorder: (from: number, to: number) => void;
  onTaskbar: () => void;
}) {
  return (
    <div
      style={{
        position: "fixed",
        top: 4,
        right: 8,
        minWidth: 180,
        padding: "6px 0",
        borderRadius: 10,
        background: "var(--ds-color-bg-alpha)",
        border: "1px solid var(--ds-color-line)",
        boxShadow: "var(--ds-shadow)",
        zIndex: 50,
        fontSize: 13,
      }}
    >
      <div style={{ padding: "2px 14px 6px", opacity: 0.55, fontSize: 11 }}>
        状态项（拖动排序）
      </div>
      {items.map((it, i) => (
        <div
          key={it.kind}
          draggable
          onDragStart={(e) => {
            e.dataTransfer.effectAllowed = "move";
            e.dataTransfer.setData("text/plain", String(i));
          }}
          onDragOver={(e) => {
            e.preventDefault();
            e.dataTransfer.dropEffect = "move";
          }}
          onDrop={(e) => {
            e.preventDefault();
            const from = Number(e.dataTransfer.getData("text/plain"));
            if (Number.isInteger(from) && from !== i) onReorder(from, i);
          }}
          onClick={() => onToggle(it.kind)}
          style={{ padding: "5px 14px", cursor: "default", display: "flex", gap: 8 }}
        >
          <span style={{ width: 14 }}>{it.visible ? "✓" : ""}</span>
          <span style={{ flex: 1 }}>{KIND_LABEL[it.kind] ?? it.kind}</span>
          <span style={{ opacity: 0.3 }}>⠿</span>
        </div>
      ))}
      <div style={{ height: 1, background: "var(--ds-color-line)", margin: "6px 0" }} />
      <div
        onClick={() => {
          onTaskbar();
          close();
        }}
        style={{ padding: "5px 14px", cursor: "default" }}
      >
        隐藏 / 恢复原任务栏
      </div>
    </div>
  );
}

export default function Menubar() {
  const [state, setState] = useState<MenubarState | null>(null);
  const [menu, setMenu] = useState(false);
  const [taskbarHidden, setTaskbarHidden] = useState<boolean | null>(null);

  const refresh = useCallback(async (withMenus: boolean) => {
    try {
      const raw = await invoke<string>("part_menubar_state", { withMenus });
      setState(JSON.parse(raw) as MenubarState);
    } catch {
      /* 后端未就绪时保持上一帧 */
    }
  }, []);

  useEffect(() => {
    void refresh(true);
    // 时间要秒级刷新；菜单结构变化很慢，每 5 次拉一次完整菜单即可
    let tick = 0;
    const id = window.setInterval(() => {
      tick += 1;
      void refresh(tick % 5 === 0);
    }, 1000);
    return () => window.clearInterval(id);
  }, [refresh]);

  useEffect(() => {
    // 前台切换：立刻重拉（带菜单，因为菜单跟着应用变）
    let un: (() => void) | undefined;
    listen<{ process: string; title: string }>("menubar:foreground", () => {
      void refresh(true);
    })
      .then((f) => {
        un = f;
      })
      .catch(() => {});
    return () => un?.();
  }, [refresh]);

  const visible = useMemo(() => {
    if (!state) return [];
    const list = state.status_items.filter((i) => i.visible);
    // 兜底：配置里一个都没勾时至少显示时间
    if (list.length === 0) return state.status_items.filter((i) => i.kind === "time");
    return list;
  }, [state]);

  const toggle = async (kind: string) => {
    if (!state) return;
    const next = state.status_items.map((i) =>
      i.kind === kind ? { ...i, visible: !i.visible } : i,
    );
    try {
      const raw = await invoke<string>("part_menubar_prefs", { statusItems: next });
      setState(JSON.parse(raw) as MenubarState);
    } catch {
      /* 忽略 */
    }
  };

  // 写配置而不是直接调 taskbar 命令：配置是唯一真源，
  // 下次启动时 spawn_menubar 会按它恢复状态；prefs 内部负责 hide/show + 起看门狗。
  // T-M3-05：拖拽排序后整表落盘，后端 normalize_status_items 保留顺序。
  const reorder = async (from: number, to: number) => {
    if (!state) return;
    const next = [...state.status_items];
    const [moved] = next.splice(from, 1);
    if (!moved) return;
    next.splice(to, 0, moved);
    try {
      const raw = await invoke<string>("part_menubar_prefs", { statusItems: next });
      setState(JSON.parse(raw) as MenubarState);
    } catch {
      /* 忽略 */
    }
  };

  const toggleTaskbar = async () => {
    const hide = !(taskbarHidden ?? state?.hide_taskbar ?? false);
    try {
      const raw = await invoke<string>("part_menubar_prefs", {
        hideTaskbar: hide,
        statusItems: state?.status_items,
      });
      setState(JSON.parse(raw) as MenubarState);
      setTaskbarHidden(hide);
    } catch {
      setTaskbarHidden(null);
    }
  };

  if (!state) {
    return <div style={{ height: "100vh", background: "var(--ds-color-bg-alpha)" }} />;
  }

  return (
    <div
      data-part="menubar"
      onContextMenu={(e) => {
        e.preventDefault();
        setMenu(true);
      }}
      style={{
        height: "100vh",
        boxSizing: "border-box",
        display: "flex",
        alignItems: "center",
        padding: "0 10px",
        gap: 4,
        background: "var(--ds-color-bg-alpha)",
        backdropFilter: "blur(24px) saturate(180%)",
        borderBottom: "1px solid var(--ds-color-hover)",
        color: "var(--ds-color-text)",
        fontFamily:
          "system-ui, -apple-system, 'Segoe UI', 'Microsoft YaHei UI', sans-serif",
        fontSize: 13,
        userSelect: "none",
        overflow: "hidden",
        whiteSpace: "nowrap",
      }}
    >
      <span style={{ fontWeight: 700, letterSpacing: 0.4, opacity: 0.95 }}>◆ Desop</span>

      {state.show_app_name && (
        <>
          <span style={{ opacity: 0.28 }}>|</span>
          <span
            data-foreground-app={state.app.process}
            title={state.app.title}
            style={{ fontWeight: 600, maxWidth: 220, overflow: "hidden", textOverflow: "ellipsis" }}
          >
            {state.app.title || state.app.process || "桌面"}
          </span>
        </>
      )}

      {state.show_menus && <AppMenus menus={state.app.menus} />}

      <div style={{ flex: 1 }} />

      <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
        {visible.map((it) => (
          <span
            key={it.kind}
            data-status={it.kind}
            title={it.kind === "time" ? state.status.date : KIND_LABEL[it.kind]}
            style={{ display: "inline-flex", alignItems: "center", gap: 4, opacity: 0.92 }}
          >
            <span style={{ fontSize: 11, opacity: 0.75 }}>{statusIcon(it.kind, state.status)}</span>
            <span style={{ fontVariantNumeric: "tabular-nums" }}>
              {statusText(it.kind, state.status)}
            </span>
          </span>
        ))}
      </div>

      {menu && (
        <BarMenu
          items={state.status_items}
          close={() => setMenu(false)}
          onToggle={(k) => void toggle(k)}
          onReorder={(from, to) => void reorder(from, to)}
          onTaskbar={() => void toggleTaskbar()}
        />
      )}
    </div>
  );
}
