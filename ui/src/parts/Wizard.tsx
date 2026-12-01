import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { PRESETS, type Preset } from "../theme/tokens";

/**
 * 首次运行向导（T-M7-07）。四步：配置位置 → 自启 → 主题 → Dock 位置。
 *
 * 渲染在设置窗口里（`index.html?page=wizard`），所以配色沿用设置页那套令牌。
 * 走完或跳过都调后端标记 `onboarded`，之后不再出现。
 */

type Status = { needed: boolean; configDir: string; exe: string; portable: boolean };

const C = {
  page: {
    position: "fixed" as const,
    inset: 0,
    display: "flex",
    flexDirection: "column" as const,
    background: "var(--ds-color-bg)",
    color: "var(--ds-color-text)",
    fontFamily: '"Segoe UI", system-ui, -apple-system, sans-serif',
    fontSize: 13,
    userSelect: "none" as const,
  },
  head: { padding: "26px 32px 10px" },
  title: { fontSize: 20, fontWeight: 600, marginBottom: 6 },
  sub: { color: "var(--ds-color-text-muted)", fontSize: 12 },
  body: { flex: 1, overflowY: "auto" as const, padding: "10px 32px" },
  foot: {
    display: "flex",
    gap: 10,
    padding: "14px 32px 22px",
    borderTop: "1px solid var(--ds-color-line)",
    background: "var(--ds-color-surface)",
  },
  card: {
    background: "var(--ds-color-surface)",
    border: "1px solid var(--ds-color-line)",
    borderRadius: 10,
    padding: 16,
    marginBottom: 12,
  },
  h: { fontSize: 14, fontWeight: 600, marginBottom: 10 },
  hint: { color: "var(--ds-color-text-muted)", fontSize: 11, marginTop: 6, lineHeight: 1.6 },
  mono: { fontFamily: "ui-monospace, SFMono-Regular, Consolas, monospace", fontSize: 11 },
  btn: {
    background: "var(--ds-color-surface-2)",
    border: "1px solid var(--ds-color-line)",
    borderRadius: 8,
    color: "var(--ds-color-text)",
    padding: "8px 16px",
    cursor: "pointer",
    fontSize: 12,
  },
  btnPrimary: {
    background: "var(--ds-color-accent)",
    border: "1px solid var(--ds-color-accent)",
    color: "var(--ds-color-on-accent)",
    borderRadius: 8,
    padding: "8px 18px",
    cursor: "pointer",
    fontSize: 12,
  },
  opt: (active: boolean) => ({
    display: "flex",
    alignItems: "center",
    gap: 10,
    padding: "10px 12px",
    marginBottom: 8,
    borderRadius: 8,
    cursor: "pointer",
    background: active ? "var(--ds-color-surface-2)" : "transparent",
    border: `1px solid ${active ? "var(--ds-color-accent)" : "var(--ds-color-line)"}`,
  }),
  dot: (active: boolean) => ({
    width: 10,
    height: 10,
    borderRadius: 5,
    flexShrink: 0,
    background: active ? "var(--ds-color-accent)" : "var(--ds-color-line)",
  }),
  dots: { display: "flex", gap: 6, marginLeft: "auto", alignItems: "center" },
};

const AUTOSTART = [
  ["off", "不自启", "手动打开 Desop（默认）"],
  ["registry", "注册表 Run 项", "最省事，用户能在任务管理器里自己关掉"],
  ["task", "任务计划", "登录时触发，可重试，最稳"],
  ["folder", "启动文件夹", "放一个快捷方式，随时删"],
] as const;

const DOCKS = [
  ["bottom", "底部", "最像 macOS，也最不挡事"],
  ["left", "左侧", "竖排，适合宽屏"],
  ["right", "右侧", "竖排，右手习惯"],
] as const;

export default function Wizard({ onDone }: { onDone?: () => void }) {
  const [step, setStep] = useState(0);
  const [status, setStatus] = useState<Status | null>(null);
  const [autostart, setAutostart] = useState("registry");
  const [preset, setPreset] = useState<Preset>("dark");
  const [dock, setDock] = useState("bottom");
  const [msg, setMsg] = useState("");

  useEffect(() => {
    invoke<Status>("wizard_status").then(setStatus).catch(() => {});
  }, []);

  const steps = useMemo(() => ["配置位置", "自启方式", "主题", "Dock 位置"], []);

  const finish = () =>
    invoke("wizard_finish", { opts: { autostart, preset, dockPosition: dock } })
      .then(() => {
        setMsg("已保存，正在按你的选择启动");
        onDone?.();
      })
      .catch((e) => setMsg(String(e)));

  const skip = () =>
    invoke("wizard_skip")
      .then(() => onDone?.())
      .catch((e) => setMsg(String(e)));

  return (
    <div style={C.page}>
      <div style={C.head}>
        <div style={C.title}>欢迎使用 Desop</div>
        <div style={C.sub}>
          第 {step + 1} / {steps.length} 步 · {steps[step]}
          {"　　四步之后就能用，随时可以在设置里改"}
        </div>
      </div>

      <div style={C.body}>
        {step === 0 && (
          <div style={C.card}>
            <div style={C.h}>配置放哪儿</div>
            <div style={{ ...C.mono, wordBreak: "break-all" }}>
              {status?.configDir || "（读取中）"}
            </div>
            <div style={C.hint}>
              {status?.portable
                ? "便携模式：配置写在 exe 旁边的 data/ 里，换机器拷整个文件夹即可。"
                : "默认写在 %APPDATA%，卸载时会被一并清掉。想要便携版，在 exe 旁边放一个 desop-portable.txt 后重启。"}
            </div>
            <div style={{ ...C.hint, marginTop: 10 }}>
              <span style={C.mono}>{status?.exe || ""}</span>
            </div>
            <div style={{ marginTop: 12 }}>
              <div
                style={C.btn}
                onClick={() =>
                  invoke("wizard_open_config_dir").catch((e) => setMsg(String(e)))
                }
              >
                打开配置目录
              </div>
            </div>
          </div>
        )}

        {step === 1 && (
          <div style={C.card}>
            <div style={C.h}>怎么启动</div>
            {AUTOSTART.map(([key, label, desc]) => (
              <div key={key} style={C.opt(autostart === key)} onClick={() => setAutostart(key)}>
                <span style={C.dot(autostart === key)} />
                <div>
                  <div>{label}</div>
                  <div style={C.hint}>{desc}</div>
                </div>
              </div>
            ))}
            <div style={C.hint}>三种方式互斥：切换时会先把另外两种清掉，不会有两个进程同时跑。</div>
          </div>
        )}

        {step === 2 && (
          <div style={C.card}>
            <div style={C.h}>挑一套配色</div>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(2, 1fr)", gap: 10 }}>
              {(Object.keys(PRESETS) as Array<Exclude<Preset, "custom">>).map((k) => {
                const p = PRESETS[k];
                const active = preset === k;
                return (
                  <div
                    key={k}
                    onClick={() => setPreset(k)}
                    style={{
                      padding: 12,
                      borderRadius: 10,
                      cursor: "pointer",
                      background: p.background,
                      color: p.text,
                      border: `2px solid ${active ? p.accent : "transparent"}`,
                    }}
                  >
                    <div style={{ fontWeight: 600, marginBottom: 8 }}>
                      {k === "light" ? "浅色" : k === "dark" ? "深色" : k === "glass" ? "毛玻璃" : "高对比"}
                    </div>
                    <div style={{ display: "flex", gap: 4 }}>
                      {[p.primary, p.background, p.accent, p.text].map((c, i) => (
                        <span
                          key={i}
                          style={{
                            width: 20,
                            height: 20,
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
            <div style={C.hint}>之后在「设置 → 外观」里随时能改，还能调主色、模糊、圆角。</div>
          </div>
        )}

        {step === 3 && (
          <div style={C.card}>
            <div style={C.h}>Dock 放哪一边</div>
            {DOCKS.map(([key, label, desc]) => (
              <div key={key} style={C.opt(dock === key)} onClick={() => setDock(key)}>
                <span style={C.dot(dock === key)} />
                <div>
                  <div>{label}</div>
                  <div style={C.hint}>{desc}</div>
                </div>
              </div>
            ))}
            <div style={C.hint}>改动需要重启 Desop 才能看到（窗口几何在启动时定）。</div>
          </div>
        )}

        <div style={C.hint}>{msg}</div>
      </div>

      <div style={C.foot}>
        <div style={C.btn} onClick={skip}>
          跳过
        </div>
        <div style={{ flex: 1 }} />
        {step > 0 && (
          <div style={C.btn} onClick={() => setStep((s) => s - 1)}>
            上一步
          </div>
        )}
        {step < steps.length - 1 ? (
          <div style={C.btnPrimary} onClick={() => setStep((s) => s + 1)}>
            下一步
          </div>
        ) : (
          <div style={C.btnPrimary} onClick={finish}>
            开始使用
          </div>
        )}
      </div>
    </div>
  );
}
