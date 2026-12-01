import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/**
 * 壁纸渲染层（M5）。窗口本身嵌在桌面图标之下（后端 `desktop_layer().embed`），
 * 所以这里只管「把这个窗口填满」——不画标题、不做交互外壳。
 *
 * 四类壁纸共用一条管线：图片 `<img>`、视频 `<video>`、网页 `<iframe>`、场景 Canvas。
 * 暂停信号来自后端（全屏检测 / 用户手动），暂停时必须停掉 RAF 与视频解码，
 * 否则「全屏时暂停」只是视觉上不动、电还是照烧。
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

interface WallpaperState {
  slots: EngineSlot[];
  paused: boolean;
  fullscreen: boolean;
  monitors: MonitorView[];
  primary: string;
  playlist: { entries: string[]; interval: number; enabled: boolean; shuffle: boolean };
  playlist_running: boolean;
  /** `fullscreen` / `user` / `battery`，null = 正在播（§6.5.3） */
  pauseReason: string | null;
  power: { onBattery: boolean; batteryPercent: number | null };
  /** 每屏实际播放参数：副屏 animate=false，只看首帧 */
  playback: { monitor: string; fps: number; animate: boolean; cappedByResolution: boolean }[];
}

const EMPTY: WallpaperConfig = {
  kind: "image",
  source: "",
  fill: "cover",
  fps: 60,
  muted: true,
  volume: 0,
  looping: true,
  web_input: false,
};

// ── 场景格式（与 src/wallpaper/renderer_scene.rs 对齐）──

interface Anim {
  property: string;
  from: number;
  to: number;
  duration: number;
  delay: number;
  easing: "linear" | "easeIn" | "easeOut" | "easeInOut";
  repeat: boolean;
}

interface LayerBase {
  type: "image" | "video" | "text" | "shape" | "particle";
  position?: [number, number];
  /** 形状/图片是 `[w,h]`，粒子是单个数（后端 `ParticleLayer::size`） */
  size?: [number, number] | number;
  animation?: Anim[];
}

interface SceneLayer extends LayerBase {
  src?: string;
  text?: string;
  font_size?: number;
  color?: string;
  shape?: "rect" | "circle" | "line";
  radius?: number;
  count?: number;
  behavior?: "float" | "rain" | "snow" | "orbit";
  parallax?: number;
  speed?: number;
  muted?: boolean;
  looping?: boolean;
  texture?: string;
}

interface Scene {
  version: number;
  size: { width: number; height: number };
  layers: SceneLayer[];
  mouse: { parallax: boolean; strength: number };
}

function ease(kind: Anim["easing"], t: number): number {
  switch (kind) {
    case "easeIn":
      return t * t;
    case "easeOut":
      return 1 - (1 - t) * (1 - t);
    case "easeInOut":
      return t < 0.5 ? 2 * t * t : 1 - 2 * (1 - t) * (1 - t);
    default:
      return t;
  }
}

/** 单条动画在 t 毫秒时的值；`repeat` 时按周期取模。 */
function animValue(a: Anim, t: number): number {
  const start = a.delay ?? 0;
  let local = t - start;
  if (local < 0) return a.from;
  if (a.repeat) {
    local %= a.duration;
  } else if (local > a.duration) {
    local = a.duration;
  }
  const k = ease(a.easing ?? "linear", local / a.duration);
  return a.from + (a.to - a.from) * k;
}

/** 把一层的动画列表压成「当前时刻的属性表」。 */
function propsAt(layer: SceneLayer, t: number): Record<string, number> {
  const out: Record<string, number> = {};
  for (const a of layer.animation ?? []) out[a.property] = animValue(a, t);
  return out;
}

/** 把 `[w,h] | number | undefined` 统一成一对，缺省用 `d`。 */
function pair(v: [number, number] | number | undefined, d: number): [number, number] {
  if (Array.isArray(v)) return v;
  if (typeof v === "number") return [v, v];
  return [d, d];
}

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  r: number;
  seed: number;
}

const FILL_CSS: Record<Fill, string> = {
  cover: "cover",
  contain: "contain",
  stretch: "fill",
  tile: "none",
  center: "none",
};

export default function Wallpaper() {
  const [state, setState] = useState<WallpaperState | null>(null);
  const [config, setConfig] = useState<WallpaperConfig>(EMPTY);
  const [scene, setScene] = useState<Scene | null>(null);
  const [paused, setPaused] = useState(false);
  /** 因 4K+60fps 被动降帧时提示一次（§6.5.3） */
  const [capNotice, setCapNotice] = useState(false);
  /** 切换壁纸的 300ms 淡入（§6.5.1） */
  const [shown, setShown] = useState(false);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const mouseRef = useRef<{ x: number; y: number }>({ x: 0.5, y: 0.5 });

  // ── 状态同步 ──
  useEffect(() => {
    let alive = true;
    invoke<WallpaperState>("wp_state")
      .then((s) => {
        if (!alive) return;
        setState(s);
        pickSlot(s);
      })
      .catch(() => {});
    const un: Array<() => void> = [];
    const wire = async () => {
      un.push(
        await listen<{ monitor: string; config: WallpaperConfig }>("wp:load", (e) => {
          setConfig(e.payload.config);
          setPaused(false);
          if (e.payload.config.kind === "scene") loadScene(e.payload.config.source);
          else setScene(null);
        }),
      );
      un.push(
        await listen("wp:clear", () => {
          setConfig(EMPTY);
          setScene(null);
        }),
      );
      un.push(
        await listen("wp:stop", () => {
          setConfig(EMPTY);
          setScene(null);
        }),
      );
      un.push(await listen<boolean>("wp:pause", (e) => setPaused(e.payload)));
      un.push(
        await listen<WallpaperState>("wp:state", (e) => {
          setState(e.payload);
          pickSlot(e.payload);
        }),
      );
    };
    wire().catch(() => {});
    return () => {
      alive = false;
      un.forEach((f) => f());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /** 本窗口对应哪一屏：优先 primary，其次第一个有配置的槽位。 */
  function pickSlot(s: WallpaperState) {
    const own =
      s.slots.find((x) => x.monitor === s.primary) ??
      s.slots.find((x) => x.monitor === "") ??
      s.slots[0];
    if (!own) {
      setConfig(EMPTY);
      setScene(null);
      return;
    }
    setConfig(own.config);
    if (own.config.kind === "scene") loadScene(own.config.source);
    else setScene(null);
  }

  function loadScene(path: string) {
    invoke<Scene>("wp_scene_load", { path })
      .then(setScene)
      .catch((e) => {
        console.warn("场景加载失败", e);
        setScene(null);
      });
  }

  // ── 视频播放控制（暂停必须真停）──
  // 本屏的实际播放参数（§6.5.3）：副屏只显示静态首帧，电池低电量直接停
  const selfPb = state?.playback?.find((p) => p.monitor === state.primary) ?? null;
  const animate = selfPb ? selfPb.animate : true;
  const still = paused || !animate;
  /** 场景渲染用后端算出的实际帧率（电池供电时会是 15） */
  const sceneFps = selfPb && selfPb.fps > 0 ? selfPb.fps : config.fps;

  useEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    if (still) {
      v.pause();
      // 副屏/暂停要停在第一帧，不能停在随机一帧上
      try {
        v.currentTime = 0;
      } catch {
        /* 元数据未就绪时设置会抛，忽略 */
      }
    } else {
      v.play().catch(() => {});
    }
  }, [still, config.source, config.kind]);

  useEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    v.muted = config.muted;
    v.volume = Math.max(0, Math.min(1, config.volume));
    v.loop = config.looping;
  }, [config.muted, config.volume, config.looping, config.kind]);

  // ── 鼠标位置（视差）──
  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      mouseRef.current = {
        x: e.clientX / Math.max(1, window.innerWidth),
        y: e.clientY / Math.max(1, window.innerHeight),
      };
    };
    window.addEventListener("mousemove", onMove);
    return () => window.removeEventListener("mousemove", onMove);
  }, []);

  // ── 场景 Canvas ──
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !scene) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const W = window.innerWidth;
    const H = window.innerHeight;
    canvas.width = Math.round(W * dpr);
    canvas.height = Math.round(H * dpr);
    canvas.style.width = `${W}px`;
    canvas.style.height = `${H}px`;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const sx = W / scene.size.width;
    const sy = H / scene.size.height;
    const images = new Map<number, HTMLImageElement>();
    scene.layers.forEach((l, i) => {
      if ((l.type === "image" || l.type === "video") && l.src) {
        const img = new Image();
        img.src = l.src;
        images.set(i, img);
      }
    });

    // 粒子初始化：雪/雨/浮游用随机速度，orbit 用按索引均匀分布的角度。
    const particles = new Map<number, Particle[]>();
    scene.layers.forEach((l, i) => {
      if (l.type !== "particle") return;
      const n = Math.min(5000, Math.max(0, l.count ?? 100));
      const arr: Particle[] = [];
      for (let k = 0; k < n; k++) {
        const seed = k / Math.max(1, n);
        arr.push({
          x: Math.random() * W,
          y: Math.random() * H,
          vx: (Math.random() - 0.5) * 0.6,
          vy: l.behavior === "rain" ? 2 + Math.random() * 2 : 0.3 + Math.random() * 0.6,
          r: typeof l.size === "number" ? l.size : 2,
          seed: seed * Math.PI * 2,
        });
      }
      particles.set(i, arr);
    });

    let raf = 0;
    const t0 = performance.now();
    let last = t0;
    const frameMs = 1000 / Math.max(1, Math.min(60, config.fps || 60));

    const draw = (now: number) => {
      if (paused) return;
      raf = requestAnimationFrame(draw);
      if (now - last < frameMs - 1) return;
      last = now;
      const t = now - t0;
      const dt = Math.min(0.05, frameMs / 1000);
      const mx = (mouseRef.current.x - 0.5) * (scene.mouse.parallax ? scene.mouse.strength : 0);

      ctx.clearRect(0, 0, W, H);
      scene.layers.forEach((layer, i) => {
        const p = propsAt(layer, t);
        const opacity = p.opacity ?? 1;
        if (opacity <= 0.001) return;
        ctx.save();
        ctx.globalAlpha = Math.min(1, Math.max(0, opacity));

        const [lx, ly] = layer.position ?? [0, 0];
        const parallax = (layer.parallax ?? 0) * mx * 80;
        const px = (lx + (p.x ?? 0)) * sx + parallax;
        const py = (ly + (p.y ?? 0)) * sy;
        const scale = p.scale ?? 1;

        if (layer.type === "image") {
          const img = images.get(i);
          if (img && img.complete && img.naturalWidth > 0) {
            const [lw, lh] = pair(layer.size, 0);
            const dw = (lw || scene.size.width) * sx * scale;
            const dh = (lh || scene.size.height) * sy * scale;
            ctx.drawImage(img, px, py, dw, dh);
          }
        } else if (layer.type === "shape") {
          const [lw, lh] = pair(layer.size, 200);
          const w = lw * sx * scale;
          const h = lh * sy * scale;
          ctx.fillStyle = layer.color ?? "var(--ds-color-on-accent)";
          ctx.strokeStyle = layer.color ?? "var(--ds-color-on-accent)";
          if (layer.shape === "circle") {
            ctx.beginPath();
            ctx.ellipse(px + w / 2, py + h / 2, w / 2, h / 2, 0, 0, Math.PI * 2);
            ctx.fill();
          } else if (layer.shape === "line") {
            ctx.lineWidth = Math.max(1, h);
            ctx.beginPath();
            ctx.moveTo(px, py);
            ctx.lineTo(px + w, py);
            ctx.stroke();
          } else {
            const r = Math.max(0, (layer.radius ?? 0) * sx);
            if (r > 0 && "roundRect" in ctx) {
              (ctx as CanvasRenderingContext2D & { roundRect: Function }).roundRect(px, py, w, h, r);
              ctx.fill();
            } else {
              ctx.fillRect(px, py, w, h);
            }
          }
        } else if (layer.type === "text") {
          const size = (layer.font_size ?? 48) * sy * scale;
          ctx.fillStyle = layer.color ?? "var(--ds-color-on-accent)";
          ctx.font = `${size}px "Segoe UI", system-ui, sans-serif`;
          ctx.textBaseline = "top";
          ctx.fillText(layer.text ?? "", px, py);
        } else if (layer.type === "particle") {
          const arr = particles.get(i) ?? [];
          ctx.fillStyle = layer.color ?? "var(--ds-color-on-accent)";
          const speed = layer.speed ?? 1;
          for (const pt of arr) {
            if (layer.behavior === "orbit") {
              pt.seed += dt * speed;
              const cx = W / 2;
              const cy = H / 2;
              const rad = Math.min(W, H) * (0.15 + (pt.seed % 1) * 0.35);
              pt.x = cx + Math.cos(pt.seed) * rad;
              pt.y = cy + Math.sin(pt.seed) * rad * 0.6;
            } else {
              pt.x += pt.vx * speed + (layer.behavior === "float" ? Math.sin(now / 1200 + pt.seed) * 0.2 : 0);
              pt.y += pt.vy * speed * (layer.behavior === "snow" ? 0.6 : 1);
              if (pt.y > H + 8) {
                pt.y = -8;
                pt.x = Math.random() * W;
              }
              if (pt.x < -8) pt.x = W + 8;
              if (pt.x > W + 8) pt.x = -8;
            }
            ctx.beginPath();
            ctx.arc(pt.x + parallax, pt.y, pt.r, 0, Math.PI * 2);
            ctx.fill();
          }
        }
        ctx.restore();
      });
    };

    if (still) {
      // 停止出帧：画一帧定格，之后不再请求
      requestAnimationFrame(draw);
      return () => {};
    }
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  }, [scene, still, sceneFps]);

  useEffect(() => {
    if (!config.source) {
      setShown(false);
      return;
    }
    setShown(false);
    const id = requestAnimationFrame(() => setShown(true));
    return () => cancelAnimationFrame(id);
  }, [config.source]);

  useEffect(() => {
    if (!selfPb?.cappedByResolution) return;
    setCapNotice(true);
    const id = window.setTimeout(() => setCapNotice(false), 4000);
    return () => window.clearTimeout(id);
  }, [selfPb?.cappedByResolution]);

  const background = useMemo(() => {
    if (config.kind === "image" && config.source) return "#000";
    return "transparent";
  }, [config.kind, config.source]);

  if (!state) return <div style={{ position: "fixed", inset: 0, background }} />;
  if (!config.source) return <div data-wallpaper="empty" style={{ position: "fixed", inset: 0, background }} />;

  return (
    <div
      data-wallpaper={config.kind}
      style={{
        position: "fixed",
        inset: 0,
        background,
        overflow: "hidden",
        cursor: "none",
        opacity: shown ? 1 : 0,
        transition: "opacity 300ms ease",
      }}
    >
      {config.kind === "image" && (
        <img
          src={config.source}
          alt=""
          draggable={false}
          style={{
            width: "100%",
            height: "100%",
            objectFit: FILL_CSS[config.fill] as React.CSSProperties["objectFit"],
            objectPosition: "center",
            backgroundRepeat: config.fill === "tile" ? "repeat" : "no-repeat",
            backgroundSize: config.fill === "tile" ? "auto" : undefined,
            userSelect: "none",
          }}
        />
      )}

      {config.kind === "video" && (
        <video
          ref={videoRef}
          src={config.source}
          autoPlay
          muted={config.muted}
          loop={config.looping}
          playsInline
          style={{ width: "100%", height: "100%", objectFit: FILL_CSS[config.fill] as React.CSSProperties["objectFit"] }}
        />
      )}

      {config.kind === "web" && (
        <iframe
          src={config.source}
          title="wallpaper"
          style={{
            width: "100%",
            height: "100%",
            border: "none",
            pointerEvents: config.web_input ? "auto" : "none",
          }}
        />
      )}

      {config.kind === "scene" && (
        <>
          <canvas ref={canvasRef} style={{ position: "absolute", inset: 0, display: "block" }} />
          {!scene && (
            <div
              style={{
                position: "absolute",
                inset: 0,
                display: "grid",
                placeItems: "center",
                color: "var(--ds-color-text-muted)",
                fontFamily: "system-ui, sans-serif",
                fontSize: 14,
              }}
            >
              场景加载中或格式不合法…
            </div>
          )}
        </>
      )}

      {capNotice && (
        <div
          data-wallpaper-cap-notice="1"
          style={{
            position: "absolute",
            right: 18,
            bottom: 18,
            padding: "8px 12px",
            borderRadius: 10,
            background: "rgba(0,0,0,0.62)",
            color: "#fff",
            fontSize: 12,
            lineHeight: 1.5,
            backdropFilter: "blur(12px)",
            maxWidth: 320,
          }}
        >
          4K 及以上分辨率已把动态帧率降到 30fps，避免 GPU 长期满载。
        </div>
      )}

      {paused && (
        <div
          data-wallpaper-paused="1"
          style={{ position: "absolute", inset: 0, background: "transparent" }}
        />
      )}
    </div>
  );
}
