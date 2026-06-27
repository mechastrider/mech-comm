import { useEffect, useRef } from "react";

const COLORS = {
  amber: "#d4a017",
  amberDim: "#8a6a10",
  border: "#444444",
  console: "#0d0d10",
  green: "#33cc66",
  greenDim: "#1c6e3a",
  surface: "#2e2e34",
  textDim: "#888888",
};

interface AudioScopeProps {
  level: number;
  listening: boolean;
  speaking: boolean;
  muted: boolean;
}

function scopeLabel(listening: boolean, speaking: boolean, muted: boolean): string {
  if (!listening) return "STANDBY";
  if (muted) return "MUTED";
  if (speaking) return "VOICE";
  return "MONITOR";
}

/// CRT-style voice carrier scope restored from the former egui widget.
/// Microphone energy drives the carrier; VAD activity boosts and highlights it.
export function AudioScope({ level, listening, speaking, muted }: AudioScopeProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const stateRef = useRef({ level, listening, speaking, muted });
  stateRef.current = { level, listening, speaking, muted };

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let timer = 0;
    let smoothedLevel = 0;

    const draw = () => {
      const state = stateRef.current;
      const dpr = window.devicePixelRatio || 1;
      const width = Math.max(1, canvas.clientWidth);
      const height = Math.max(1, canvas.clientHeight);
      const pixelWidth = Math.round(width * dpr);
      const pixelHeight = Math.round(height * dpr);

      if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
        canvas.width = pixelWidth;
        canvas.height = pixelHeight;
      }

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, width, height);

      const time = performance.now() / 1000;
      const targetLevel = state.listening
        ? Math.min(1, Math.max(0, state.level))
        : 0;
      smoothedLevel += (targetLevel - smoothedLevel) * (state.speaking ? 0.32 : 0.16);
      const energy = Math.max(smoothedLevel, state.speaking ? 0.22 : 0);

      ctx.fillStyle = COLORS.surface;
      ctx.fillRect(0, 0, width, height);
      ctx.strokeStyle = COLORS.border;
      ctx.lineWidth = 1;
      ctx.strokeRect(0.5, 0.5, width - 1, height - 1);

      const screen = { x: 5.5, y: 4.5, w: width - 11, h: height - 9 };
      ctx.fillStyle = COLORS.console;
      ctx.fillRect(screen.x, screen.y, screen.w, screen.h);
      ctx.strokeStyle = COLORS.amberDim;
      ctx.strokeRect(screen.x, screen.y, screen.w, screen.h);

      ctx.strokeStyle = "rgba(138, 106, 16, 0.22)";
      ctx.lineWidth = 1;
      for (let i = 1; i < 6; i += 1) {
        const x = screen.x + (screen.w * i) / 6;
        ctx.beginPath();
        ctx.moveTo(x, screen.y);
        ctx.lineTo(x, screen.y + screen.h);
        ctx.stroke();
      }
      for (let i = 1; i < 3; i += 1) {
        const y = screen.y + (screen.h * i) / 3;
        ctx.beginPath();
        ctx.moveTo(screen.x, y);
        ctx.lineTo(screen.x + screen.w, y);
        ctx.stroke();
      }

      const signal = !state.listening
        ? COLORS.textDim
        : state.muted
          ? COLORS.amber
          : state.speaking
            ? COLORS.green
            : COLORS.greenDim;
      const scope = {
        x: screen.x + 8,
        y: screen.y + 3,
        w: screen.w - 16,
        h: screen.h - 6,
      };
      const centerY = scope.y + scope.h / 2;

      const barCount = 22;
      const barWidth = Math.max(1, (scope.w / barCount) * 0.48);
      ctx.fillStyle = signal;
      ctx.globalAlpha = state.listening ? (state.speaking ? 0.24 : 0.13) : 0.06;
      for (let i = 0; i < barCount; i += 1) {
        const t = i / (barCount - 1);
        const x = scope.x + scope.w * t;
        const motion =
          (Math.sin(time * 3.1 + i * 0.83) + Math.cos(time * 1.7 + i * 1.91)) *
          0.5;
        const idle = 0.08 + 0.04 * Math.abs(Math.sin(time * 2 + i));
        const barEnergy = idle + energy * (0.35 + 0.65 * Math.abs(motion));
        const barHeight = Math.min(scope.h, Math.max(1, scope.h * barEnergy));
        ctx.fillRect(x - barWidth / 2, centerY - barHeight / 2, barWidth, barHeight);
      }
      ctx.globalAlpha = 1;

      const amplitude = scope.h * (0.08 + energy * 0.44);
      const drawCarrier = (lineWidth: number, alpha: number) => {
        ctx.beginPath();
        for (let i = 0; i < 96; i += 1) {
          const t = i / 95;
          const x = scope.x + scope.w * t;
          const carrier =
            Math.sin(t * 42 + time * 7) * 0.55 +
            Math.sin(t * 83 - time * 4.2) * 0.3 +
            Math.cos(t * 131 + time * 2.1) * 0.15;
          const envelope = 0.55 + 0.45 * Math.abs(Math.sin(t * Math.PI * 2));
          const y = centerY - carrier * envelope * amplitude;
          if (i === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.strokeStyle = signal;
        ctx.globalAlpha = alpha;
        ctx.lineWidth = lineWidth;
        ctx.stroke();
      };
      drawCarrier(4, state.listening ? 0.28 + energy * 0.22 : 0.18);
      drawCarrier(1.4, state.listening ? 1 : 0.65);
      ctx.globalAlpha = 1;

      ctx.font = "8px MechMono, Consolas, monospace";
      ctx.textBaseline = "top";
      ctx.fillStyle = COLORS.amber;
      ctx.fillText("VOICE CARRIER", screen.x + 5, screen.y + 1);
      ctx.fillStyle = signal;
      ctx.textAlign = "right";
      ctx.fillText(
        scopeLabel(state.listening, state.speaking, state.muted),
        screen.x + screen.w - 5,
        screen.y + 1,
      );
      ctx.textAlign = "left";

      ctx.fillStyle = "rgba(0, 0, 0, 0.12)";
      for (let y = screen.y + 1; y < screen.y + screen.h; y += 3) {
        ctx.fillRect(screen.x, y, screen.w, 1);
      }

      timer = window.setTimeout(draw, state.listening ? 33 : 250);
    };

    draw();
    return () => window.clearTimeout(timer);
  }, []);

  const label = scopeLabel(listening, speaking, muted);
  return (
    <canvas
      aria-label={`Voice carrier: ${label.toLowerCase()}`}
      className={`carrier-scope ${listening ? "listening" : "standby"} ${
        speaking ? "speaking" : ""
      }`}
      ref={canvasRef}
      role="img"
      title="Voice carrier scope: microphone energy and VAD speech activity."
    />
  );
}
