import { useEffect, useRef } from "react";

import { useI18n, type Dict } from "../i18n";
import { createScopeDrawState, drawAudioScope } from "../scopeDraw";

// Localized counterpart of scopeLabel() for the accessible name; the canvas
// itself keeps drawing the English instrument markings (see scopeDraw.ts).
function scopeStateText(
  listening: boolean,
  speaking: boolean,
  muted: boolean,
  t: Dict,
): string {
  if (!listening) return t.scope_state_standby;
  if (muted) return t.scope_state_muted;
  if (speaking) return t.scope_state_voice;
  return t.scope_state_monitor;
}

interface AudioScopeProps {
  level: number;
  listening: boolean;
  speaking: boolean;
  muted: boolean;
}

/// CRT-style voice carrier scope restored from the former egui widget.
/// Microphone energy drives the carrier; VAD activity boosts and highlights it.
export function AudioScope({ level, listening, speaking, muted }: AudioScopeProps) {
  const { t } = useI18n();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const stateRef = useRef({ level, listening, speaking, muted });
  stateRef.current = { level, listening, speaking, muted };

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const drawState = createScopeDrawState();
    let frameId = 0;

    const draw = (nowMs: number) => {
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
      drawAudioScope(ctx, width, height, state, drawState, nowMs);
      frameId = window.requestAnimationFrame(draw);
    };

    frameId = window.requestAnimationFrame(draw);
    return () => window.cancelAnimationFrame(frameId);
  }, []);

  return (
    <canvas
      aria-label={t.scope_aria(scopeStateText(listening, speaking, muted, t))}
      className={`carrier-scope ${listening ? "listening" : "standby"} ${
        speaking ? "speaking" : ""
      }`}
      ref={canvasRef}
      role="img"
      title={t.scope_title}
    />
  );
}
