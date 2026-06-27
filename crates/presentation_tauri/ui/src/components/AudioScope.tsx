import { useEffect, useRef } from "react";

/// Decorative voice carrier scope: a sine carrier whose amplitude tracks the
/// microphone energy (snapshot.metrics.audio_level), mirroring egui's
/// voice_carrier_scope. Dimmed when the pipeline is idle or the channel muted.
export function AudioScope({
  level,
  active,
  muted,
}: {
  level: number;
  active: boolean;
  muted: boolean;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const levelRef = useRef(level);
  levelRef.current = level;
  const activeRef = useRef(active);
  activeRef.current = active;
  const mutedRef = useRef(muted);
  mutedRef.current = muted;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let raf = 0;
    let phase = 0;
    const w = canvas.width;
    const h = canvas.height;

    const draw = () => {
      ctx.clearRect(0, 0, w, h);
      const amp = activeRef.current ? Math.max(0.05, levelRef.current) : 0.04;
      const color = mutedRef.current
        ? "#8a6a10"
        : activeRef.current
          ? "#33cc66"
          : "#8a6a10";
      ctx.strokeStyle = color;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      for (let x = 0; x < w; x++) {
        const t = (x / w) * Math.PI * 6 + phase;
        const y = h / 2 + Math.sin(t) * (h / 2 - 2) * amp;
        if (x === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
      phase += 0.25;
      raf = requestAnimationFrame(draw);
    };
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  }, []);

  return (
    <canvas
      className="carrier-scope"
      ref={canvasRef}
      width={64}
      height={28}
      title="Voice carrier scope driven by microphone energy."
    />
  );
}
