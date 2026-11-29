// The Sovngarde emblem (same art as public/sovngarde.svg) with living details:
// the aurora ribbons drift, the gate glow breathes and stars twinkle.

import { motion } from "motion/react";
import { useId } from "react";

export function Emblem({ size = 32, animated = true, className }: { size?: number; animated?: boolean; className?: string }) {
  const raw = useId().replace(/:/g, "");
  const id = (name: string) => `${raw}-${name}`;
  const url = (name: string) => `url(#${id(name)})`;

  return (
    <svg viewBox="0 0 512 512" width={size} height={size} className={className} aria-hidden>
      <defs>
        <linearGradient id={id("frame")} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#f6dc9b" />
          <stop offset="0.5" stopColor="#d4a24c" />
          <stop offset="1" stopColor="#8a5f1f" />
        </linearGradient>
        <linearGradient id={id("sky")} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#101d33" />
          <stop offset="0.65" stopColor="#0a1220" />
          <stop offset="1" stopColor="#05070b" />
        </linearGradient>
        <linearGradient id={id("aurora")} x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#2dd4bf" stopOpacity="0" />
          <stop offset="0.3" stopColor="#2dd4bf" />
          <stop offset="0.6" stopColor="#6fd3f7" />
          <stop offset="1" stopColor="#a78bfa" stopOpacity="0.2" />
        </linearGradient>
        <linearGradient id={id("peak")} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#f1f8ff" />
          <stop offset="0.55" stopColor="#8fb4d1" />
          <stop offset="1" stopColor="#1c2c42" />
        </linearGradient>
        <linearGradient id={id("peakBack")} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#5d7c99" />
          <stop offset="1" stopColor="#0f1a2b" />
        </linearGradient>
        <radialGradient id={id("glow")} cx="0.5" cy="0.62" r="0.5">
          <stop offset="0" stopColor="#ffe7a8" stopOpacity="0.95" />
          <stop offset="0.35" stopColor="#e9c46a" stopOpacity="0.45" />
          <stop offset="1" stopColor="#e9c46a" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={id("gate")} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#fff3cf" />
          <stop offset="1" stopColor="#e9c46a" />
        </linearGradient>
        <clipPath id={id("inner")}>
          <rect x="44" y="44" width="424" height="424" rx="104" />
        </clipPath>
      </defs>

      <rect x="20" y="20" width="472" height="472" rx="124" fill={url("frame")} />
      <rect x="44" y="44" width="424" height="424" rx="104" fill={url("sky")} />

      <g clipPath={url("inner")}>
        {[
          [128, 118, 2.6],
          [392, 96, 2.2],
          [332, 148, 1.8],
          [186, 84, 1.6],
        ].map(([cx, cy, r], i) => (
          <motion.circle
            key={i}
            cx={cx}
            cy={cy}
            r={r}
            fill="#dbeafe"
            initial={{ opacity: 0.7 }}
            animate={animated ? { opacity: [0.3, 1, 0.3] } : undefined}
            transition={{ duration: 2.4 + i * 0.7, repeat: Infinity, ease: "easeInOut", delay: i * 0.4 }}
          />
        ))}
        <motion.path
          d="M30 196 C 130 112, 262 232, 482 120 L482 158 C 270 262, 140 150, 30 236 Z"
          fill={url("aurora")}
          initial={{ opacity: 0.75 }}
          animate={animated ? { opacity: [0.5, 0.9, 0.5], x: [-10, 10, -10], y: [0, -6, 0] } : undefined}
          transition={{ duration: 9, repeat: Infinity, ease: "easeInOut" }}
        />
        <motion.path
          d="M30 238 C 160 170, 300 262, 482 196 L482 214 C 300 284, 160 196, 30 258 Z"
          fill={url("aurora")}
          initial={{ opacity: 0.35 }}
          animate={animated ? { opacity: [0.2, 0.55, 0.2], x: [8, -8, 8] } : undefined}
          transition={{ duration: 11, repeat: Infinity, ease: "easeInOut" }}
        />

        <motion.circle
          cx="256"
          cy="318"
          r="150"
          fill={url("glow")}
          style={{ transformOrigin: "256px 318px" }}
          animate={animated ? { scale: [1, 1.08, 1], opacity: [0.85, 1, 0.85] } : undefined}
          transition={{ duration: 4.2, repeat: Infinity, ease: "easeInOut" }}
        />

        <path d="M30 372 L120 284 L170 326 L236 250 L300 318 L352 270 L482 372 L482 482 L30 482 Z" fill={url("peakBack")} />
        <path d="M30 420 L150 300 L206 352 L256 296 L308 352 L364 300 L482 420 L482 482 L30 482 Z" fill={url("peak")} />
        <path d="M150 300 L178 328 L164 324 L152 338 L138 320 Z" fill="#ffffff" opacity="0.9" />
        <path d="M364 300 L392 328 L376 326 L364 338 L350 322 Z" fill="#ffffff" opacity="0.9" />

        <path d="M206 468 L206 318 A50 50 0 0 1 306 318 L306 468 Z" fill="#05070b" opacity="0.55" />
        <path d="M220 468 L220 322 A36 36 0 0 1 292 322 L292 468 Z" fill={url("gate")} />
        <path
          d="M206 468 L206 318 A50 50 0 0 1 306 318 L306 468"
          fill="none"
          stroke={url("frame")}
          strokeWidth="10"
          strokeLinejoin="round"
        />
        <path d="M256 238 L268 262 L256 286 L244 262 Z" fill={url("frame")} />
      </g>

      <rect x="44" y="44" width="424" height="424" rx="104" fill="none" stroke="#ffffff" strokeOpacity="0.08" strokeWidth="2" />
    </svg>
  );
}
