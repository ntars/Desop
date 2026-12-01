import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** 与 Rust 侧 `parts::dock::DockItemView` 对齐。 */
export interface DockItemView {
  id: string;
  kind: "app" | "folder" | "separator" | "trash" | "shell";
  path: string;
  label: string;
  running: boolean;
  minimized: number;
  group: string | null;
  has_custom_icon: boolean;
}

/** 与 Rust 侧 `parts::dock::DockGroupView` 对齐（T-M2-13）。 */
export interface DockGroupView {
  group: string | null;
  items: DockItemView[];
}

export interface DockState {
  position: string;
  icon_size: number;
  auto_hide: string;
  hover_delay: number;
  visible: boolean;
  animation: string;
  items: DockItemView[];
  groups: DockGroupView[];
}

const FALLBACK: DockState = {
  position: "bottom",
  icon_size: 56,
  auto_hide: "never",
  hover_delay: 0,
  visible: true,
  animation: "spring",
  items: [],
  groups: [],
};

/** 手册 §6.2 的度量关系，与 Rust `dock::metrics` 保持一致。 */
export function metrics(iconSize: number) {
  const icon = Math.min(96, Math.max(32, iconSize));
  return {
    icon,
    barHeight: icon + 16,
    gap: Math.max(1, Math.round(icon * 0.18)),
    radius: Math.max(1, Math.round(icon * 0.22)),
    dot: 4,
  };
}

/** T-M2-08：三条放大曲线，与 Rust `dock::animation_timing` 一一对应。 */
export function timingOf(animation: string): string {
  switch (animation) {
    case "linear":
      return "linear";
    case "ease":
      return "cubic-bezier(0.25, 0.1, 0.25, 1)";
    default:
      return "cubic-bezier(0.34, 1.56, 0.64, 1)";
  }
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    console.warn(`[dock] ${cmd} 失败`, e);
    return null;
  }
}

function DockIcon({ id, size, radius }: { id: string; size: number; radius: number }) {
  const [src, setSrc] = useState<string>("");

  useEffect(() => {
    let alive = true;
    setSrc("");
    void call<string>("part_dock_icon", { id }).then((url) => {
      if (alive && url) setSrc(url);
    });
    return () => {
      alive = false;
    };
  }, [id]);

  return (
    <img
      src={src || undefined}
      alt=""
      draggable={false}
      style={{
        width: size,
        height: size,
        borderRadius: radius,
        display: "block",
        // 手册 §6.2：阴影向下 2px、模糊 4px、黑 20%
        filter: "var(--ds-shadow)",
        background: src ? "transparent" : "var(--ds-color-hover)",
      }}
    />
  );
}

const btnStyle = (active: boolean): React.CSSProperties => ({
  border: "1px solid var(--ds-color-line)",
  background: active ? "var(--ds-color-accent)" : "var(--ds-color-hover)",
  color: "var(--ds-color-on-accent)",
  borderRadius: 6,
  padding: "2px 8px",
  fontSize: 11,
  cursor: "pointer",
});

const rowStyle: React.CSSProperties = {
  display: "flex",
  gap: 6,
  alignItems: "center",
  padding: "4px 8px",
  fontSize: 12,
  color: "var(--ds-color-text)",
  whiteSpace: "nowrap",
};

const menuBox: React.CSSProperties = {
  position: "fixed",
  padding: 8,
  borderRadius: 10,
  background: "var(--ds-color-bg-alpha)",
  backdropFilter: "blur(20px)",
  border: "1px solid var(--ds-color-line)",
  boxShadow: "var(--ds-shadow)",
  zIndex: 20,
};

function placeMenu(at: { x: number; y: number }, w: number, h: number): React.CSSProperties {
  return {
    left: Math.max(4, Math.min(at.x, window.innerWidth - w - 4)),
    top: Math.max(4, Math.min(at.y, window.innerHeight - h - 4)),
  };
}

/** 全局偏好菜单：位置 / 尺寸 / 自动隐藏 / 动画（T-M2-11/12、T-M2-08）。 */
function DockMenu({
  state,
  at,
  onClose,
  onPrefs,
}: {
  state: DockState;
  at: { x: number; y: number };
  onClose: () => void;
  onPrefs: (p: {
    position?: string;
    icon_size?: number;
    auto_hide?: string;
    animation?: string;
  }) => void;
}) {
  return (
    <div data-menu="dock" onMouseLeave={onClose} style={{ ...menuBox, width: 244, ...placeMenu(at, 244, 190) }}>
      <div style={rowStyle}>
        <span style={{ width: 44, opacity: 0.7 }}>位置</span>
        {(["bottom", "left", "right"] as const).map((p) => (
          <button key={p} style={btnStyle(state.position === p)} onClick={() => onPrefs({ position: p })}>
            {p === "bottom" ? "底" : p === "left" ? "左" : "右"}
          </button>
        ))}
      </div>
      <div style={rowStyle}>
        <span style={{ width: 44, opacity: 0.7 }}>尺寸</span>
        <button style={btnStyle(false)} onClick={() => onPrefs({ icon_size: state.icon_size - 8 })}>
          −
        </button>
        <span style={{ width: 26, textAlign: "center" }}>{state.icon_size}</span>
        <button style={btnStyle(false)} onClick={() => onPrefs({ icon_size: state.icon_size + 8 })}>
          +
        </button>
      </div>
      <div style={rowStyle}>
        <span style={{ width: 44, opacity: 0.7 }}>隐藏</span>
        {(["never", "always", "fullscreen"] as const).map((a) => (
          <button key={a} style={btnStyle(state.auto_hide === a)} onClick={() => onPrefs({ auto_hide: a })}>
            {a === "never" ? "从不" : a === "always" ? "总是" : "全屏"}
          </button>
        ))}
      </div>
      <div style={rowStyle}>
        <span style={{ width: 44, opacity: 0.7 }}>动画</span>
        {(["spring", "ease", "linear"] as const).map((a) => (
          <button key={a} style={btnStyle(state.animation === a)} onClick={() => onPrefs({ animation: a })}>
            {a === "spring" ? "弹性" : a === "ease" ? "缓动" : "匀速"}
          </button>
        ))}
      </div>
      <div style={{ ...rowStyle, opacity: 0.5, fontSize: 11 }}>位置变更需重启 Desop 生效</div>
    </div>
  );
}

/** 单项菜单：更改图标 / 恢复默认图标 / 隐藏到 Dock（T-M2-09、T-M2-14）。 */
function ItemMenu({
  item,
  at,
  onClose,
  onPickIcon,
  onClearIcon,
  onHide,
}: {
  item: DockItemView;
  at: { x: number; y: number };
  onClose: () => void;
  onPickIcon: () => void;
  onClearIcon: () => void;
  onHide: () => void;
}) {
  const line: React.CSSProperties = {
    display: "block",
    width: "100%",
    textAlign: "left",
    border: "none",
    background: "transparent",
    color: "var(--ds-color-text)",
    fontSize: 12,
    padding: "6px 8px",
    borderRadius: 6,
    cursor: "pointer",
  };
  return (
    <div data-menu="item" onMouseLeave={onClose} style={{ ...menuBox, width: 180, ...placeMenu(at, 180, 110) }}>
      <div style={{ ...rowStyle, padding: "2px 8px 6px", opacity: 0.6, fontSize: 11 }}>{item.label}</div>
      <button style={line} onClick={onPickIcon}>
        更改图标…
      </button>
      <button
        style={{ ...line, opacity: item.has_custom_icon ? 1 : 0.4 }}
        disabled={!item.has_custom_icon}
        onClick={onClearIcon}
      >
        恢复默认图标
      </button>
      <button style={{ ...line, opacity: item.running ? 1 : 0.4 }} disabled={!item.running} onClick={onHide}>
        隐藏到 Dock
      </button>
    </div>
  );
}

interface ItemProps {
  item: DockItemView;
  m: ReturnType<typeof metrics>;
  hoverDelay: number;
  timing: string;
  onActivate: (id: string) => void;
  onMenu: (id: string, at: { x: number; y: number }) => void;
  onDragStart: (id: string) => void;
  onDropOn: (id: string) => void;
}

function DockItemButton({
  item,
  m,
  hoverDelay,
  timing,
  onActivate,
  onMenu,
  onDragStart,
  onDropOn,
}: ItemProps) {
  const [hover, setHover] = useState(false);
  const timer = useRef<number | null>(null);

  const enter = () => {
    if (hoverDelay <= 0) {
      setHover(true);
      return;
    }
    timer.current = window.setTimeout(() => setHover(true), hoverDelay);
  };
  const leave = () => {
    if (timer.current !== null) {
      window.clearTimeout(timer.current);
      timer.current = null;
    }
    setHover(false);
  };

  useEffect(
    () => () => {
      if (timer.current !== null) window.clearTimeout(timer.current);
    },
    []
  );

  if (item.kind === "separator") {
    return (
      <div
        aria-hidden
        style={{
          width: 1,
          height: m.icon * 0.7,
          background: "var(--ds-color-line)",
          margin: `0 ${m.gap}px`,
          alignSelf: "center",
        }}
      />
    );
  }

  return (
    <button
      type="button"
      onClick={() => onActivate(item.id)}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onMenu(item.id, { x: e.clientX, y: e.clientY });
      }}
      onMouseEnter={enter}
      onMouseLeave={leave}
      title={item.label}
      draggable
      onDragStart={(e) => {
        e.dataTransfer.effectAllowed = "move";
        onDragStart(item.id);
      }}
      onDragOver={(e) => e.preventDefault()}
      onDrop={(e) => {
        e.preventDefault();
        onDropOn(item.id);
      }}
      style={{
        position: "relative",
        border: "none",
        padding: 0,
        background: "transparent",
        cursor: "pointer",
        width: m.icon,
        height: m.icon,
        marginLeft: m.gap / 2,
        marginRight: m.gap / 2,
        alignSelf: "center",
        transform: hover ? "translateY(-8px) scale(1.5)" : "translateY(0) scale(1)",
        transformOrigin: "bottom center",
        transition: `transform 180ms ${timing}`,
        willChange: "transform",
      }}
    >
      <DockIcon id={item.id} size={m.icon} radius={m.radius} />
      {item.running && (
        <span
          data-dot="running"
          style={{
            position: "absolute",
            left: "50%",
            bottom: -m.dot - 3,
            width: m.dot,
            height: m.dot,
            marginLeft: -m.dot / 2,
            borderRadius: "50%",
            background: item.minimized > 0 ? "var(--ds-color-on-accent)" : "var(--ds-color-text-muted)",
          }}
        />
      )}
    </button>
  );
}

/** 折叠的分组（T-M2-13）：显示首个图标 + 数量角标，点击展开。 */
function GroupStack({
  name,
  items,
  m,
  timing,
  onExpand,
}: {
  name: string;
  items: DockItemView[];
  m: ReturnType<typeof metrics>;
  timing: string;
  onExpand: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      title={`${name}（${items.length} 项，点击展开）`}
      onClick={onExpand}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        position: "relative",
        border: "none",
        padding: 0,
        background: "transparent",
        cursor: "pointer",
        width: m.icon,
        height: m.icon,
        marginLeft: m.gap / 2,
        marginRight: m.gap / 2,
        alignSelf: "center",
        transform: hover ? "translateY(-8px) scale(1.3)" : "none",
        transformOrigin: "bottom center",
        transition: `transform 180ms ${timing}`,
      }}
    >
      {/* 堆叠效果：后面两张虚影卡 */}
      <span
        aria-hidden
        style={{
          position: "absolute",
          inset: 0,
          borderRadius: m.radius,
          background: "var(--ds-color-line)",
          transform: "translate(4px, -4px)",
        }}
      />
      <span
        aria-hidden
        style={{
          position: "absolute",
          inset: 0,
          borderRadius: m.radius,
          background: "var(--ds-color-line)",
          transform: "translate(2px, -2px)",
        }}
      />
      <DockIcon id={items[0].id} size={m.icon} radius={m.radius} />
      <span
        style={{
          position: "absolute",
          right: -4,
          top: -4,
          minWidth: 16,
          height: 16,
          padding: "0 4px",
          borderRadius: 8,
          background: "var(--ds-color-accent)",
          color: "var(--ds-color-on-accent)",
          fontSize: 10,
          lineHeight: "16px",
          textAlign: "center",
        }}
      >
        {items.length}
      </span>
    </button>
  );
}

/** Dock 主组件（T-M2-01/04/06/07/08/09/10/11/12/13/14 的渲染面）。 */
export default function Dock({ compact = false }: { compact?: boolean }) {
  const [state, setState] = useState<DockState>(FALLBACK);
  const [hovered, setHovered] = useState(false);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const [itemMenu, setItemMenu] = useState<{ id: string; x: number; y: number } | null>(null);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [fullscreen, setFullscreen] = useState(false);
  const dragId = useRef<string | null>(null);

  const refresh = useCallback(async () => {
    const raw = await call<string>("part_dock_state");
    if (!raw) return;
    try {
      setState(JSON.parse(raw) as DockState);
    } catch (e) {
      console.warn("[dock] 状态解析失败", e);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // T-M2-12：仅「全屏时隐藏」需要后端判定，结果由 Rust 轮询后推送
  useEffect(() => {
    let un: (() => void) | undefined;
    void listen<boolean>("dock:fullscreen", (e) => setFullscreen(Boolean(e.payload))).then((f) => {
      un = f;
    });
    return () => {
      un?.();
    };
  }, []);

  const activate = useCallback(
    async (id: string) => {
      const outcome = await call<string>("part_dock_click", { id });
      if (outcome) window.setTimeout(() => void refresh(), 400);
    },
    [refresh]
  );

  const dropOn = useCallback(
    async (targetId: string) => {
      const from = dragId.current;
      dragId.current = null;
      if (!from || from === targetId) return;

      const ids = state.items.map((i) => i.id);
      const fromIdx = ids.indexOf(from);
      const toIdx = ids.indexOf(targetId);
      if (fromIdx < 0 || toIdx < 0) return;
      ids.splice(toIdx, 0, ...ids.splice(fromIdx, 1));

      setState({ ...state, items: ids.map((id) => state.items.find((i) => i.id === id)!) });
      await call("part_dock_reorder", { ids });
    },
    [state]
  );

  const prefs = useCallback(
    async (p: {
      position?: string;
      icon_size?: number;
      auto_hide?: string;
      animation?: string;
    }) => {
      await call("part_dock_prefs", p);
      setMenu(null);
      await refresh();
    },
    [refresh]
  );

  const pickIcon = useCallback(
    async (id: string) => {
      setItemMenu(null);
      const picked = await call<string>("part_dock_set_icon", { id });
      if (picked && picked !== "cancelled") await refresh();
    },
    [refresh]
  );

  const clearIcon = useCallback(
    async (id: string) => {
      setItemMenu(null);
      await call("part_dock_clear_icon", { id });
      await refresh();
    },
    [refresh]
  );

  const hideItem = useCallback(
    async (id: string) => {
      setItemMenu(null);
      await call("part_dock_hide", { id });
      await refresh();
    },
    [refresh]
  );

  // 副屏精简（T-M6-09）：图标缩到 78%，间距按同比例收，窄屏上不挤成一坨
  const m = useMemo(() => metrics(compact ? Math.round(state.icon_size * 0.78) : state.icon_size), [
    state.icon_size,
    compact,
  ]);
  const vertical = state.position === "left" || state.position === "right";
  const timing = useMemo(() => timingOf(state.animation), [state.animation]);

  // 自动隐藏：never 常显；always 悬停才出现；fullscreen 只有全屏时才隐藏
  const hidden =
    (state.auto_hide === "always" || (state.auto_hide === "fullscreen" && fullscreen)) && !hovered;

  const container: React.CSSProperties = {
    position: "fixed",
    display: "flex",
    flexDirection: vertical ? "column" : "row",
    alignItems: "center",
    justifyContent: "center",
    padding: `${m.gap}px ${Math.round(m.radius / 2)}px`,
    borderRadius: Math.round(m.radius * 1.2),
    background: "var(--ds-color-bg-alpha)",
    backdropFilter: "blur(24px) saturate(160%)",
    border: "1px solid var(--ds-color-line)",
    boxShadow: "var(--ds-shadow)",
    userSelect: "none",
    transition: "opacity 160ms ease, transform 160ms ease",
    opacity: hidden ? 0 : 1,
    pointerEvents: hidden ? "none" : "auto",
  };

  const pos: React.CSSProperties =
    state.position === "left"
      ? { left: 8, top: "50%", transform: hovered ? "translateY(-50%)" : "translate(-110%, -50%)" }
      : state.position === "right"
        ? { right: 8, top: "50%", transform: hovered ? "translateY(-50%)" : "translate(110%, -50%)" }
        : {
            left: "50%",
            bottom: 8,
            transform: hidden ? "translate(-50%, 110%)" : "translate(-50%, 0)",
          };

  const renderItem = (item: DockItemView) => (
    <DockItemButton
      key={item.id}
      item={item}
      m={m}
      hoverDelay={state.hover_delay}
      timing={timing}
      onActivate={activate}
      onMenu={(id, at) => setItemMenu({ id, ...at })}
      onDragStart={(id) => {
        dragId.current = id;
      }}
      onDropOn={dropOn}
    />
  );

  const menuItem = itemMenu ? state.items.find((i) => i.id === itemMenu.id) : undefined;

  return (
    <>
      <div
        data-part="dock"
        data-position={state.position}
        data-animation={state.animation}
        onMouseEnter={() => setHovered(true)}
        onMouseLeave={() => {
          setHovered(false);
          setMenu(null);
          setItemMenu(null);
        }}
        onContextMenu={(e) => {
          e.preventDefault();
          setMenu({ x: e.clientX, y: e.clientY });
        }}
        style={{ ...container, ...pos }}
      >
        {state.groups.map((g) => {
          const key = g.group ? `g:${g.group}` : `i:${g.items[0]?.id ?? "none"}`;
          if (g.group && g.items.length > 1 && !expanded[g.group]) {
            return (
              <GroupStack
                key={key}
                name={g.group}
                items={g.items}
                m={m}
                timing={timing}
                onExpand={() => setExpanded((p) => ({ ...p, [g.group!]: true }))}
              />
            );
          }
          return g.items.map(renderItem);
        })}
      </div>

      {menu &&(
        <DockMenu state={state} at={menu} onClose={() => setMenu(null)} onPrefs={prefs} />
      )}
      {itemMenu && menuItem && (
        <ItemMenu
          item={menuItem}
          at={itemMenu}
          onClose={() => setItemMenu(null)}
          onPickIcon={() => void pickIcon(menuItem.id)}
          onClearIcon={() => void clearIcon(menuItem.id)}
          onHide={() => void hideItem(menuItem.id)}
        />
      )}
    </>
  );
}
