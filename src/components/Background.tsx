// The living backdrop: a night sky with twinkling stars, falling snow, the
// occasional shooting star, a drifting aurora, and three mountain ranges that
// shift with the pointer for depth. Everything stays behind the UI and pauses
// when the window is hidden or the user prefers reduced motion.

import { motion, useMotionValue, useReducedMotion, useSpring, useTransform } from "motion/react";
import { useEffect, useRef } from "react";
import { useStore } from "@/lib/store";

export function Background() {
  const ready = useStore((s) => s.status?.ready === true);
  const running = useStore((s) => s.running);
  return <Sky ready={ready} running={running} />;
}

/** The night sky itself, without the store: the installer uses it too. */
export function Sky({ ready = false, running = false }: { ready?: boolean; running?: boolean }) {
  const mx = useMotionValue(0);
  const my = useMotionValue(0);
  const sx = useSpring(mx, { stiffness: 35, damping: 18 });
  const sy = useSpring(my, { stiffness: 35, damping: 18 });

  useEffect(() => {
    const onMove = (e: PointerEvent) => {
      mx.set(e.clientX / window.innerWidth - 0.5);
      my.set(e.clientY / window.innerHeight - 0.5);
    };
    window.addEventListener("pointermove", onMove, { passive: true });
    return () => window.removeEventListener("pointermove", onMove);
  }, [mx, my]);

  const auroraX = useTransform(sx, (v) => v * -24);
  const auroraY = useTransform(sy, (v) => v * -10);
  const farX = useTransform(sx, (v) => v * -10);
  const midX = useTransform(sx, (v) => v * -22);
  const nearX = useTransform(sx, (v) => v * -40);
  const nearY = useTransform(sy, (v) => v * -6);

  return (
    <div aria-hidden className="pointer-events-none fixed inset-0 overflow-hidden">
      {/* Night gradient */}
      <div className="absolute inset-0 bg-[radial-gradient(120%_80%_at_50%_-10%,#13233d_0%,#0a1220_45%,#05070b_100%)]" />

      {/* Aurora */}
      <motion.div className="absolute inset-0" style={{ x: auroraX, y: auroraY }}>
        <div
          className="aurora-blob aurora-a"
          style={{
            left: "-10%",
            top: "-22%",
            width: "70vw",
            height: "60vh",
            background: "radial-gradient(closest-side, rgb(45 212 191 / 0.30), rgb(45 212 191 / 0.10) 55%, transparent)",
          }}
        />
        <div
          className="aurora-blob aurora-b"
          style={{
            right: "-12%",
            top: "-18%",
            width: "65vw",
            height: "58vh",
            background: "radial-gradient(closest-side, rgb(167 139 250 / 0.26), rgb(167 139 250 / 0.08) 55%, transparent)",
          }}
        />
        <div
          className="aurora-blob aurora-c"
          style={{
            left: "20%",
            top: "-8%",
            width: "60vw",
            height: "45vh",
            background: "radial-gradient(closest-side, rgb(111 211 247 / 0.22), rgb(111 211 247 / 0.06) 55%, transparent)",
          }}
        />
        {/* Ribbon curtains */}
        <div
          className="aurora-ribbon absolute"
          style={{
            left: "-10%",
            right: "-10%",
            top: "6%",
            height: "26vh",
            background:
              "linear-gradient(90deg, transparent 0%, rgb(45 212 191 / 0.0) 8%, rgb(45 212 191 / 0.22) 28%, rgb(111 211 247 / 0.26) 50%, rgb(167 139 250 / 0.18) 72%, transparent 92%)",
            maskImage: "linear-gradient(180deg, transparent 0%, #000 35%, #000 55%, transparent 100%)",
            WebkitMaskImage: "linear-gradient(180deg, transparent 0%, #000 35%, #000 55%, transparent 100%)",
            filter: "blur(2px)",
            mixBlendMode: "screen",
          }}
        />
        {/* A warm Sovngarde glow that brightens when the game is ready or work is running */}
        <motion.div
          className="aurora-blob"
          style={{
            left: "30%",
            bottom: "-30%",
            width: "40vw",
            height: "55vh",
            background: "radial-gradient(closest-side, rgb(233 196 106 / 0.22), rgb(233 196 106 / 0.05) 60%, transparent)",
          }}
          animate={{ opacity: ready ? 1 : running ? 0.8 : 0.45, scale: ready ? 1.15 : 1 }}
          transition={{ duration: 2.4, ease: "easeInOut" }}
        />
      </motion.div>

      <SkyCanvas />

      {/* Mountains */}
      <motion.svg
        className="absolute bottom-0 left-[-6%] h-[38vh] w-[112%]"
        viewBox="0 0 1440 320"
        preserveAspectRatio="none"
        style={{ x: farX }}
      >
        <defs>
          <linearGradient id="bg-far" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#3b5878" stopOpacity="0.55" />
            <stop offset="1" stopColor="#0b1422" stopOpacity="0.9" />
          </linearGradient>
        </defs>
        <path
          d="M0,210 L80,176 L140,196 L220,132 L280,166 L340,112 L400,156 L470,104 L540,146 L600,94 L660,136 L740,84 L820,146 L880,116 L960,166 L1040,104 L1100,146 L1180,96 L1260,156 L1340,124 L1440,166 L1440,320 L0,320 Z"
          fill="url(#bg-far)"
        />
        <path
          d="M0,210 L80,176 L140,196 L220,132 L280,166 L340,112 L400,156 L470,104 L540,146 L600,94 L660,136 L740,84 L820,146 L880,116 L960,166 L1040,104 L1100,146 L1180,96 L1260,156 L1340,124 L1440,166"
          fill="none"
          stroke="#b8ecff"
          strokeOpacity="0.16"
          strokeWidth="1.2"
          vectorEffect="non-scaling-stroke"
        />
      </motion.svg>
      <div className="absolute inset-x-0 bottom-[10vh] h-[18vh] bg-gradient-to-t from-[#0a1220]/0 via-[#9fd6ee]/[0.035] to-transparent" />
      <motion.svg
        className="absolute bottom-0 left-[-6%] h-[30vh] w-[112%]"
        viewBox="0 0 1440 320"
        preserveAspectRatio="none"
        style={{ x: midX }}
      >
        <defs>
          <linearGradient id="bg-mid" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#22344d" />
            <stop offset="1" stopColor="#080d16" />
          </linearGradient>
        </defs>
        <path
          d="M0,250 L60,222 L130,242 L210,182 L260,208 L320,162 L390,214 L450,194 L520,234 L590,174 L640,198 L700,142 L770,204 L840,184 L900,224 L980,164 L1050,208 L1120,178 L1200,228 L1270,194 L1350,234 L1440,204 L1440,320 L0,320 Z"
          fill="url(#bg-mid)"
        />
        <path
          d="M0,250 L60,222 L130,242 L210,182 L260,208 L320,162 L390,214 L450,194 L520,234 L590,174 L640,198 L700,142 L770,204 L840,184 L900,224 L980,164 L1050,208 L1120,178 L1200,228 L1270,194 L1350,234 L1440,204"
          fill="none"
          stroke="#dff6ff"
          strokeOpacity="0.12"
          strokeWidth="1"
          vectorEffect="non-scaling-stroke"
        />
      </motion.svg>
      <motion.svg
        className="absolute bottom-[-2vh] left-[-6%] h-[20vh] w-[112%]"
        viewBox="0 0 1440 320"
        preserveAspectRatio="none"
        style={{ x: nearX, y: nearY }}
      >
        <path
          d="M0,250 L90,214 L170,240 L260,184 L340,232 L430,200 L520,246 L610,206 L700,240 L790,192 L880,238 L970,210 L1060,250 L1150,200 L1240,240 L1330,212 L1440,244 L1440,320 L0,320 Z"
          fill="#05080e"
        />
      </motion.svg>

      {/* Vignette and grain */}
      <div className="absolute inset-0 bg-[radial-gradient(130%_100%_at_50%_40%,transparent_55%,rgb(0_0_0/0.55)_100%)]" />
      <div className="grain absolute inset-0" />
    </div>
  );
}

interface Star {
  x: number;
  y: number;
  r: number;
  phase: number;
  speed: number;
}
interface Flake {
  x: number;
  y: number;
  r: number;
  vy: number;
  vx: number;
  phase: number;
  alpha: number;
}
interface Meteor {
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
}

function SkyCanvas() {
  const ref = useRef<HTMLCanvasElement>(null);
  const reduced = useReducedMotion();

  useEffect(() => {
    const canvas = ref.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;

    let w = 0;
    let h = 0;
    let raf = 0;
    let stars: Star[] = [];
    let flakes: Flake[] = [];
    let meteor: Meteor | null = null;
    let nextMeteor = performance.now() + 6000;
    let last = performance.now();

    const newFlake = (anywhere: boolean): Flake => {
      const depth = Math.random();
      return {
        x: Math.random() * w,
        y: anywhere ? Math.random() * h : -8,
        r: 0.5 + depth * 1.9,
        vy: 10 + depth * 34,
        vx: -4 + Math.random() * 8,
        phase: Math.random() * Math.PI * 2,
        alpha: 0.18 + depth * 0.5,
      };
    };

    const resize = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      w = window.innerWidth;
      h = window.innerHeight;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      canvas.style.width = `${w}px`;
      canvas.style.height = `${h}px`;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      stars = Array.from({ length: Math.round((w * h) / 8500) }, () => ({
        x: Math.random() * w,
        y: Math.random() * h * 0.62,
        r: Math.random() < 0.08 ? 1.3 + Math.random() * 0.6 : 0.25 + Math.random() * 0.9,
        phase: Math.random() * Math.PI * 2,
        speed: 0.35 + Math.random() * 1.4,
      }));
      flakes = Array.from({ length: Math.round(w / 15) }, () => newFlake(true));
    };

    const draw = (now: number, animate: boolean) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const t = now / 1000;
      ctx.clearRect(0, 0, w, h);

      ctx.fillStyle = "#e6f6ff";
      for (const s of stars) {
        const fadeToHorizon = 1 - (s.y / (h * 0.62)) * 0.6;
        ctx.globalAlpha = (0.2 + 0.6 * (0.5 + 0.5 * Math.sin(t * s.speed + s.phase))) * fadeToHorizon;
        ctx.beginPath();
        ctx.arc(s.x, s.y, s.r, 0, Math.PI * 2);
        ctx.fill();
      }

      if (animate) {
        if (!meteor && now > nextMeteor) {
          meteor = { x: w * (0.15 + Math.random() * 0.7), y: h * (0.04 + Math.random() * 0.2), vx: -520 - Math.random() * 260, vy: 180 + Math.random() * 120, life: 1 };
          nextMeteor = now + 9000 + Math.random() * 14000;
        }
        if (meteor) {
          meteor.x += meteor.vx * dt;
          meteor.y += meteor.vy * dt;
          meteor.life -= dt * 1.25;
          const tailX = meteor.x - meteor.vx * 0.16;
          const tailY = meteor.y - meteor.vy * 0.16;
          const g = ctx.createLinearGradient(meteor.x, meteor.y, tailX, tailY);
          g.addColorStop(0, `rgba(255,255,255,${Math.max(0, meteor.life)})`);
          g.addColorStop(1, "rgba(184,236,255,0)");
          ctx.globalAlpha = 1;
          ctx.strokeStyle = g;
          ctx.lineWidth = 1.4;
          ctx.beginPath();
          ctx.moveTo(meteor.x, meteor.y);
          ctx.lineTo(tailX, tailY);
          ctx.stroke();
          if (meteor.life <= 0) meteor = null;
        }
      }

      ctx.fillStyle = "#f5fbff";
      for (const f of flakes) {
        if (animate) {
          f.y += f.vy * dt;
          f.x += (f.vx + Math.sin(t * 0.7 + f.phase) * 9) * dt;
          if (f.y > h + 8 || f.x < -10 || f.x > w + 10) Object.assign(f, newFlake(false));
        }
        ctx.globalAlpha = f.alpha;
        ctx.beginPath();
        ctx.arc(f.x, f.y, f.r, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.globalAlpha = 1;
    };

    const loop = (now: number) => {
      draw(now, true);
      raf = requestAnimationFrame(loop);
    };

    resize();
    const onResize = () => {
      resize();
      if (reduced) draw(performance.now(), false);
    };
    window.addEventListener("resize", onResize);

    const start = () => {
      cancelAnimationFrame(raf);
      last = performance.now();
      if (reduced) draw(last, false);
      else raf = requestAnimationFrame(loop);
    };
    const onVisibility = () => {
      if (document.hidden) cancelAnimationFrame(raf);
      else start();
    };
    document.addEventListener("visibilitychange", onVisibility);
    start();

    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("resize", onResize);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [reduced]);

  return <canvas ref={ref} className="absolute inset-0" />;
}
