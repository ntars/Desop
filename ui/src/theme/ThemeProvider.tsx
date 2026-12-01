import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { applyTheme, PRESETS, type Theme, type Preset } from "./tokens";

/**
 * 主题同步：每个窗口各自订阅 `theme:change`。
 *
 * 为什么不在窗口创建时把 CSS 变量写进 HTML：同一个前端产物被 6 个窗口共用，
 * 主题切换必须**同时**生效；每个窗口自己监听事件是最省事也最不容易漏的做法。
 */
export function useThemeSync(): Theme {
  const [theme, setTheme] = useState<Theme>(PRESETS.dark);

  useEffect(() => {
    let alive = true;
    invoke<Theme>("theme_state")
      .then((t) => {
        if (!alive) return;
        setTheme(t);
        applyTheme(t);
      })
      .catch(() => {
        // 浏览器预览/后端未就绪：用深色兜底，界面不应因此白屏
        applyTheme(PRESETS.dark);
      });

    let un: (() => void) | undefined;
    listen<Theme>("theme:change", (e) => {
      setTheme(e.payload);
      applyTheme(e.payload);
    })
      .then((f) => {
        if (alive) un = f;
        else f();
      })
      .catch(() => {});

    return () => {
      alive = false;
      un?.();
    };
  }, []);

  return theme;
}

/** 设置页用：切换预设（后端会落盘并广播）。 */
export async function setPreset(preset: Exclude<Preset, "custom">): Promise<Theme> {
  return invoke<Theme>("theme_preset", { preset });
}

/** 设置页用：提交完整主题。 */
export async function setTheme(theme: Theme): Promise<Theme> {
  return invoke<Theme>("theme_set", { theme });
}

export async function resetTheme(): Promise<Theme> {
  return invoke<Theme>("theme_reset");
}
