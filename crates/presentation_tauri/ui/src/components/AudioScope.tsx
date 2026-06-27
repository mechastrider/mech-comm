import { useEffect, useRef } from "react";

import {
  createScopeDrawState,
  drawAudioScope,
  scopeLabel,
} from "../scopeDraw";

interface AudioScopeProps {
  level: number;
  listening: boolean;
  speaking: boolean;
  muted: boolean;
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
