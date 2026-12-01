import { useEffect, useState } from "react";
import { currentMonitor as getMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import Dock from "./parts/Dock";
import Menubar from "./parts/Menubar";
import Widgets from "./parts/Widgets";
import Island from "./parts/Island";
import Mission from "./parts/Mission";
import Wallpaper from "./parts/Wallpaper";
import Settings from "./parts/Settings";
import { useThemeSync } from "./theme/ThemeProvider";

/**
 * 按 `?part=` 查询参数把同一个前端产物分发给不同部件窗口（手册 §3.3：一个产物多窗口）。
 * M1 只有 wallpaper 探针；M2 起依次接入 dock / menubar / widgets / island。
 */
type Part =
  | "wallpaper"
  | "dock"
  | "menubar"
  | "widgets"
  | "island"
  | "mission"
  | "settings"
  | "default";

function readPart(): Part {
  // 真机上同一个前端产物被多个窗口共用，靠窗口 label 区分；
  // 浏览器里预览时没有 Tauri 运行时，退回 ?part= 查询参数。
  let label = "";
  try {
    label = getCurrentWindow().label;
  } catch {
    label = "";
  }
  const p = label || new URLSearchParams(window.location.search).get("part") || "";
  switch (p) {
    case "wallpaper":
    case "dock":
    case "menubar":
    case "widgets":
    case "island":
    case "mission":
    case "settings":
      return p;
    default:
      return "default";
  }
}

/**
 * T-M6-08/09：部件窗口要按「它自己所在那块屏」的配置决定显不显示。
 * 单窗口版本里每个部件窗口只画自己，所以这里只做粗粒度开关：
 * 用户在某块屏上关掉某部件 → 该屏上的这个窗口不渲染内容（省 GPU，也不误触）。
 */
type ScreenCfg = {
  compact: boolean;
  dock: boolean;
  menubar: boolean;
  widgets: boolean;
  island: boolean;
  name: string;
};

function useScreenConfig(enabled: boolean): ScreenCfg | null {
  const [cfg, setCfg] = useState<ScreenCfg | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    (async () => {
      try {
        const mon = await getMonitor();
        const id = mon?.name ?? "";
        const c = await invoke<ScreenCfg>("display_resolve", { id });
        if (alive) setCfg(c);
      } catch {
        /* 浏览器预览没有 Tauri 运行时，保持 null = 全部显示 */
      }
    })();
    return () => {
      alive = false;
    };
  }, [enabled]);
  return cfg;
}

export default function App() {
  const [part] = useState<Part>(readPart);
  const screen = useScreenConfig(
    part === "dock" || part === "menubar" || part === "widgets" || part === "island",
  );
  // 配置没到时先按「显示」处理，避免启动瞬间闪一下空白
  const allowed = (key: keyof ScreenCfg) => !screen || screen[key] !== false;
  const [version, setVersion] = useState("0.0.1");
  // 主题在窗口级同步：所有部件共用同一份 CSS 变量（T-M6-01/02）
  useThemeSync();

  useEffect(() => {
    document.title = `Desop ${part} ${version}`;
    document.documentElement.style.background = "transparent";
    document.body.style.margin = "0";
    document.body.style.background = "transparent";
  }, [part, version]);

  if (part === "wallpaper") {
    return <Wallpaper />;
  }

  if (part === "dock") {
    return allowed("dock") ? <Dock compact={!!screen?.compact} /> : null;
  }

  if (part === "menubar") {
    return allowed("menubar") ? <Menubar /> : null;
  }

  if (part === "widgets") {
    return allowed("widgets") ? <Widgets /> : null;
  }

  if (part === "island") {
    return allowed("island") ? <Island /> : null;
  }

  if (part === "settings") {
    return <Settings />;
  }

  if (part === "mission") {
    return <Mission />;
  }

  return (
    <main
      style={{
        display: "grid",
        placeItems: "center",
        height: "100vh",
        margin: 0,
        fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif",
        background: "transparent",
        color: "var(--ds-color-text)",
        userSelect: "none",
      }}
    >
      <div style={{ textAlign: "center" }}>
        <h1 style={{ margin: 0, fontWeight: 600 }}>Desop</h1>
        <p style={{ opacity: 0.7 }}>M1 桌面层 · v{version}</p>
        <button onClick={() => setVersion("0.0.1")}>就绪</button>
      </div>
    </main>
  );
}
