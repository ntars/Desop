import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/**
 * 「应用」页：自启（T-M7-03）、自动更新（T-M7-05）、卸载清理（T-M7-06）、关于。
 * 全是低频操作，放一页比散在各处好找。
 */

type AutoStartState = { mode: string; active: string[]; exe: string; stale: boolean };
type Step = { target: string; ok: boolean; note: string };
type GuardState = { enabled: boolean; path: string | null; running: boolean; pid: number | null };
type UpdateInfo = {
  current: string;
  latest: string;
  hasUpdate: boolean;
  url: string;
  notes: string;
  assetUrl: string | null;
  assetSize: number;
  publishedAt: string;
};

const MODES: Array<[string, string, string]> = [
  ["off", "不自启", "只在手动点开时运行"],
  ["registry", "注册表 Run 项", "最简单，任务管理器里可关"],
  ["task", "任务计划", "登录触发，最稳"],
  ["folder", "启动文件夹", "一个快捷方式，删了就没"],
];

const C = {
  card: {
    background: "var(--ds-color-surface)",
    border: "1px solid var(--ds-color-line)",
    borderRadius: 10,
    padding: 16,
    marginBottom: 14,
  },
  h: { fontSize: 13, fontWeight: 600, marginBottom: 12 },
  row: { display: "flex", alignItems: "center", gap: 12, marginBottom: 10 },
  label: { width: 96, color: "var(--ds-color-text-muted)", flexShrink: 0 },
  hint: { color: "var(--ds-color-text-muted)", fontSize: 11, marginTop: 6, lineHeight: 1.6 },
  mono: { fontFamily: "ui-monospace, SFMono-Regular, Consolas, monospace", fontSize: 11 },
  btn: {
    background: "var(--ds-color-surface-2)",
    border: "1px solid var(--ds-color-line)",
    borderRadius: 6,
    color: "var(--ds-color-text)",
    padding: "6px 12px",
    cursor: "pointer",
    fontSize: 12,
  },
  btnPrimary: {
    background: "var(--ds-color-accent)",
    border: "1px solid var(--ds-color-accent)",
    color: "var(--ds-color-on-accent)",
    borderRadius: 6,
    padding: "6px 12px",
    cursor: "pointer",
    fontSize: 12,
  },
  btnDanger: {
    background: "var(--ds-color-danger-bg)",
    border: "1px solid var(--ds-color-danger-bg)",
    color: "var(--ds-color-danger)",
    borderRadius: 6,
    padding: "6px 12px",
    cursor: "pointer",
    fontSize: 12,
  },
  opt: (active: boolean) => ({
    display: "flex",
    alignItems: "center",
    gap: 10,
    padding: "8px 10px",
    marginBottom: 6,
    borderRadius: 8,
    cursor: "pointer",
    border: `1px solid ${active ? "var(--ds-color-accent)" : "var(--ds-color-line)"}`,
    background: active ? "var(--ds-color-surface-2)" : "transparent",
  }),
  dot: (active: boolean) => ({
    width: 8,
    height: 8,
    borderRadius: 4,
    flexShrink: 0,
    background: active ? "var(--ds-color-accent)" : "var(--ds-color-line)",
  }),
  steps: { display: "flex", flexDirection: "column" as const, gap: 4, marginTop: 8 },
  step: (ok: boolean) => ({
    display: "flex",
    gap: 8,
    fontSize: 11,
    color: ok ? "var(--ds-color-text-muted)" : "var(--ds-color-danger)",
    fontFamily: "ui-monospace, SFMono-Regular, Consolas, monospace",
  }),
};

interface GameModeState {
  on: boolean;
  config: { auto: boolean; manual: boolean; forceOff: boolean };
  systemFullscreen: boolean;
  pollMs: number;
}

export default function AppSettings() {
  const [auto, setAuto] = useState<AutoStartState | null>(null);
  const [upd, setUpd] = useState<UpdateInfo | null>(null);
  const [busy, setBusy] = useState("");
  const [msg, setMsg] = useState("");
  const [steps, setSteps] = useState<Step[]>([]);
  const [confirmPurge, setConfirmPurge] = useState(false);
  const [guard, setGuard] = useState<GuardState | null>(null);
  const [game, setGame] = useState<GameModeState | null>(null);

  const refreshAuto = () => invoke<AutoStartState>("autostart_get").then(setAuto).catch(() => {});

  const refreshGame = () =>
    invoke<string>("part_game_mode_state")
      .then((raw) => setGame(JSON.parse(raw) as GameModeState))
      .catch(() => {});

  useEffect(() => {
    void refreshAuto();
    void refreshGame();
    invoke<GuardState>("guard_state").then(setGuard).catch(() => {});
    let un: (() => void) | undefined;
    listen("game:mode", () => void refreshGame())
      .then((f) => {
        un = f;
      })
      .catch(() => {});
    return () => un?.();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const setGameMode = (patch: { auto?: boolean; manual?: boolean; forceOff?: boolean }) => {
    invoke<string>("part_game_mode_set", patch)
      .then((raw) => setGame(JSON.parse(raw) as GameModeState))
      .catch((e) => setMsg(String(e)));
  };

  const toggleGuard = (enabled: boolean) => {
    invoke<GuardState>("guard_set", { enabled })
      .then((g) => {
        setGuard(g);
        setMsg(
          enabled
            ? g.running
              ? `守护进程已在跑（pid ${g.pid}）`
              : "已开启，但没找到 desop-watchdog.exe——安装包或压缩包可能不完整"
            : "已关闭守护：主程序崩溃后需手动重开（下次启动不再拉起）",
        );
      })
      .catch((e) => setMsg(String(e)));
  };

  const setMode = (mode: string) => {
    setBusy("autostart");
    invoke<AutoStartState>("autostart_set", { mode })
      .then((s) => {
        setAuto(s);
        setMsg(
          mode === "off"
            ? "已关闭自启"
            : s.stale
              ? "设置完成，但系统里没查到对应项（可能被安全软件拦了）"
              : "自启已生效",
        );
      })
      .catch((e) => setMsg(String(e)))
      .finally(() => setBusy(""));
  };

  const checkUpdate = () => {
    setBusy("check");
    setMsg("正在查 GitHub Releases…");
    invoke<UpdateInfo>("update_check")
      .then((i) => {
        setUpd(i);
        setMsg(
          i.hasUpdate
            ? `发现新版本 ${i.latest}（当前 ${i.current}）`
            : i.latest
              ? `已是最新（${i.current}）`
              : i.notes || "没查到版本信息",
        );
      })
      .catch((e) => setMsg(String(e)))
      .finally(() => setBusy(""));
  };

  const doUpdate = () => {
    if (!upd?.assetUrl) return;
    setBusy("download");
    setMsg("正在下载…（窗口会关闭并自动重启）");
    invoke<string>("update_download", {
      url: upd.assetUrl,
      version: upd.latest,
      size: upd.assetSize,
    })
      .then((path) => invoke("update_apply", { path }))
      .catch((e) => setMsg(String(e)))
      .finally(() => setBusy(""));
  };

  const inspect = () => {
    setBusy("inspect");
    invoke<Step[]>("uninstall_inspect")
      .then((s) => {
        setSteps(s);
        setMsg(s.every((x) => x.ok) ? "没有发现残留" : "发现一些残留项，见下方列表");
      })
      .catch((e) => setMsg(String(e)))
      .finally(() => setBusy(""));
  };

  const purge = () => {
    if (!confirmPurge) {
      setConfirmPurge(true);
      setMsg("再点一次「确认清除」——这会删掉配置、自启项与右键菜单，无法撤销");
      return;
    }
    setBusy("purge");
    invoke<Step[]>("uninstall_purge")
      .then((s) => {
        setSteps(s);
        setConfirmPurge(false);
        setMsg(s.every((x) => x.ok) ? "已清干净" : "有几步没成功，见下方");
        void refreshAuto();
      })
      .catch((e) => setMsg(String(e)))
      .finally(() => setBusy(""));
  };

  return (
    <>
      <div style={C.card}>
        <div style={C.h}>开机自启（三种方式互斥）</div>
        {MODES.map(([key, label, desc]) => (
          <div key={key} style={C.opt(auto?.mode === key)} onClick={() => !busy && setMode(key)}>
            <span style={C.dot(auto?.mode === key)} />
            <div>
              <div>{label}</div>
              <div style={C.hint}>{desc}</div>
            </div>
          </div>
        ))}
        <div style={C.hint}>
          系统里实际生效的项：
          <span style={C.mono}> {auto?.active.length ? auto.active.join(" + ") : "无"}</span>
          {auto?.stale && (
            <span style={{ color: "var(--ds-color-warn)" }}>
              {" "}
              · 与设置不一致，点上面同一项可重装
            </span>
          )}
        </div>
        <div style={{ ...C.hint, wordBreak: "break-all" }}>exe：{auto?.exe || "—"}</div>
      </div>

      <div style={C.card}>
        <div style={C.h}>崩溃自恢复（守护进程）</div>
        <div style={C.row}>
          <div style={C.label}>开关</div>
          <div style={{ ...C.opt(false), marginBottom: 0 }} onClick={() => toggleGuard(false)}>
            <span style={C.dot(!guard?.enabled)} />
            <span>关闭</span>
          </div>
          <div style={{ ...C.opt(!!guard?.enabled), marginBottom: 0 }} onClick={() => toggleGuard(true)}>
            <span style={C.dot(!!guard?.enabled)} />
            <span>开启</span>
          </div>
          <span style={C.hint}>
            {guard?.running ? `运行中 · pid ${guard.pid}` : "未运行"}
          </span>
        </div>
        <div style={{ ...C.hint, wordBreak: "break-all" }}>
          {guard?.path || "找不到 desop-watchdog.exe（应与主程序同目录）"}
        </div>
        <div style={C.hint}>
          被任务管理器强杀后 3 秒内自动拉起；托盘「退出」不会触发（退出前会留再见标记）。
        </div>
      </div>

      <div style={C.card}>
        <div style={C.h}>游戏模式（§6.9）</div>
        <div style={C.row}>
          <div style={C.label}>当前</div>
          <span style={{ ...C.mono, color: game?.on ? "var(--ds-color-accent)" : undefined }}>
            {game?.on ? "已开启" : "关闭"}
          </span>
          <div style={C.btn} onClick={() => setGameMode({ manual: !game?.config.manual, forceOff: false })}>
            {game?.config.manual ? "手动关闭" : "立即开启"}
          </div>
          <div style={C.btn} onClick={() => setGameMode({ forceOff: !game?.config.forceOff, manual: false })}>
            {game?.config.forceOff ? "取消强制关闭" : "强制关闭"}
          </div>
        </div>
        <div style={C.row}>
          <div style={C.label}>全屏游戏自动开启</div>
          <div
            onClick={() => setGameMode({ auto: !game?.config.auto })}
            style={{ cursor: "default", opacity: 0.9 }}
          >
            {game?.config.auto ? "✓ 已启用" : "未启用"}
          </div>
          <div style={C.hint}>
            系统信号：{game?.systemFullscreen ? "检测到 D3D 全屏独占" : "无"}
          </div>
        </div>
        <div style={C.hint}>
          开启后：壁纸停止出帧、小组件与菜单栏轮询降到 {game?.pollMs ? game.pollMs / 1000 : 5}s、毛玻璃与阴影关闭。
          判据用系统的 SHQueryUserNotificationState，不猜进程名——普通全屏浏览器视频不会误触发。
        </div>
      </div>

      <div style={C.card}>
        <div style={C.h}>自动更新</div>
        <div style={C.row}>
          <div style={C.label}>当前版本</div>
          <span style={C.mono}>{upd?.current || "0.0.1"}</span>
          <div style={C.btn} onClick={() => !busy && checkUpdate()}>
            {busy === "check" ? "检查中…" : "检查更新"}
          </div>
          {upd?.url && (
            <div style={C.btn} onClick={() => invoke("update_open_page", { url: upd.url })}>
              打开 Release 页
            </div>
          )}
        </div>
        {upd?.hasUpdate && (
          <>
            <div style={C.hint}>
              新版本 {upd.latest}
              {upd.publishedAt ? ` · 发布于 ${upd.publishedAt.slice(0, 10)}` : ""}
              {upd.assetSize ? ` · ${(upd.assetSize / 1048576).toFixed(1)} MB` : ""}
            </div>
            {upd.notes && (
              <pre
                style={{
                  ...C.mono,
                  whiteSpace: "pre-wrap",
                  maxHeight: 140,
                  overflowY: "auto",
                  background: "var(--ds-color-surface-2)",
                  padding: 10,
                  borderRadius: 8,
                  marginTop: 8,
                }}
              >
                {upd.notes.slice(0, 2000)}
              </pre>
            )}
            {upd.assetUrl ? (
              <div
                style={{ ...C.btnPrimary, marginTop: 10, display: "inline-block" }}
                onClick={() => !busy && doUpdate()}
              >
                {busy === "download" ? "下载中…" : "下载并重启"}
              </div>
            ) : (
              <div style={C.hint}>这个 Release 没有 .exe 资产，请到 Release 页手动下载。</div>
            )}
          </>
        )}
        <div style={C.hint}>
          不会静默替换：必须点「下载并重启」，退出后由脚本覆盖 exe 再启动。
        </div>
      </div>

      <div style={C.card}>
        <div style={C.h}>卸载清理（R-DES-22）</div>
        <div style={C.row}>
          <div style={C.btn} onClick={() => !busy && inspect()}>
            {busy === "inspect" ? "检查中…" : "检查残留"}
          </div>
          <div style={C.btnDanger} onClick={() => !busy && purge()}>
            {confirmPurge ? "确认清除" : "清除全部痕迹"}
          </div>
        </div>
        <div style={C.hint}>
          清除范围：自启项（三种）、右键菜单三条动词、HKCU\Software\Desop、配置与缓存目录、
          开始菜单程序组。清完 Desop 会变成「从没装过」的状态，下次启动重新走向导。
        </div>
        <div style={C.steps}>
          {steps.map((s, i) => (
            <div key={i} style={C.step(s.ok)}>
              <span>{s.ok ? "✓" : "✗"}</span>
              <span>{s.target}</span>
              <span>· {s.note}</span>
            </div>
          ))}
        </div>
      </div>

      <div style={C.card}>
        <div style={C.h}>关于</div>
        <div style={C.hint}>
          Desop · Windows 桌面外壳重制。Dock / 菜单栏 / 小组件 / 灵动岛 / 壁纸 / 主题，
          全部单进程、单 exe。
        </div>
        <div style={{ ...C.hint, marginTop: 8 }}>配置与日志都在「外观」页顶上那个目录里。</div>
      </div>

      <div style={{ ...C.hint, color: "var(--ds-color-text)" }}>{msg}</div>
    </>
  );
}
