export const SCOPE_COLORS = {
  amber: "#d4a017",
  amberDim: "#8a6a10",
  border: "#444444",
  console: "#0d0d10",
  green: "#33cc66",
  greenDim: "#1c6e3a",
  surface: "#2e2e34",
  textDim: "#888888",
} as const;

export interface ScopeVisualState {
  level: number;
  listening: boolean;
  speaking: boolean;
  muted: boolean;
}

export interface ScopeDrawState {
  smoothedLevel: number;
  noiseDrifts: Float32Array;
  lastTickMs: number;
}

export function createScopeDrawState(): ScopeDrawState {
  return {
    smoothedLevel: 0,
    noiseDrifts: new Float32Array(8),
    lastTickMs: 0,
  };
}

export function scopeLabel(
  listening: boolean,
  speaking: boolean,
  muted: boolean,
): string {
  if (!listening) return "STANDBY";
  if (muted) return "MUTED";
  if (speaking) return "VOICE";
  return "MONITOR";
}

function signalColor(state: ScopeVisualState): string {
  if (!state.listening) return SCOPE_COLORS.textDim;
  if (state.muted) return SCOPE_COLORS.amber;
  if (state.speaking) return SCOPE_COLORS.green;
  return SCOPE_COLORS.greenDim;
}

function tickNoise(drifts: Float32Array, dt: number): void {
  for (let i = 0; i < drifts.length; i += 1) {
    drifts[i] += (Math.random() - 0.5) * dt * (1.4 + i * 0.22);
    drifts[i] *= Math.exp(-dt * 1.8);
  }
}

function stepEnergy(
  state: ScopeVisualState,
  drawState: ScopeDrawState,
  dt: number,
): number {
  const targetLevel = state.listening
    ? Math.min(1, Math.max(0, state.level))
    : 0;
  const smoothRate = state.speaking ? 14 : state.listening ? 9 : 6;
  const blend = 1 - Math.exp(-dt * smoothRate);
  drawState.smoothedLevel += (targetLevel - drawState.smoothedLevel) * blend;
  if (state.speaking) {
    return Math.max(drawState.smoothedLevel, 0.22);
  }
  return drawState.smoothedLevel;
}

function carrierSample(
  t: number,
  time: number,
  drifts: Float32Array,
  energy: number,
): number {
  const jitter =
    Math.sin(t * 17.3 + time * 3.7 + drifts[3]) * 0.1 +
    Math.sin(t * 61 + time * 5.3 + drifts[4]) * 0.07 +
    Math.sin(t * 113 + time * 2.9 + drifts[5]) * 0.05;
  const carrier =
    Math.sin(t * 42 + time * 7 + drifts[0]) * 0.52 +
    Math.sin(t * 83 - time * 4.2 + drifts[1]) * 0.28 +
    Math.cos(t * 131 + time * 2.1 + drifts[2]) * 0.14 +
    jitter * (0.25 + energy * 0.75);
  const envelope =
    0.55 + 0.45 * Math.abs(Math.sin(t * Math.PI * 2 + drifts[6] * 0.2));
  return carrier * envelope;
}

export function drawAudioScope(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  state: ScopeVisualState,
  drawState: ScopeDrawState,
  nowMs: number,
): void {
  const dt =
    drawState.lastTickMs > 0
      ? Math.min(0.1, (nowMs - drawState.lastTickMs) / 1000)
      : 1 / 60;
  drawState.lastTickMs = nowMs;
  tickNoise(drawState.noiseDrifts, dt);
  const energy = stepEnergy(state, drawState, dt);
  const time = nowMs / 1000;

  ctx.fillStyle = SCOPE_COLORS.surface;
  ctx.fillRect(0, 0, width, height);
  ctx.strokeStyle = SCOPE_COLORS.border;
  ctx.lineWidth = 1;
  ctx.strokeRect(0.5, 0.5, width - 1, height - 1);

  const screen = { x: 5.5, y: 4.5, w: width - 11, h: height - 9 };
  ctx.fillStyle = SCOPE_COLORS.console;
  ctx.fillRect(screen.x, screen.y, screen.w, screen.h);
  ctx.strokeStyle = SCOPE_COLORS.amberDim;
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

  const signal = signalColor(state);
  const scope = {
    x: screen.x + 8,
    y: screen.y + 3,
    w: screen.w - 16,
    h: screen.h - 6,
  };
  const centerY = scope.y + scope.h / 2;
  const quiet = energy < 0.04;
  const barFloor = quiet ? 0.02 : 0.06;

  const barCount = 22;
  const barWidth = Math.max(1, (scope.w / barCount) * 0.48);
  ctx.fillStyle = signal;
  ctx.globalAlpha = state.listening ? (state.speaking ? 0.24 : 0.13) : 0.04;
  for (let i = 0; i < barCount; i += 1) {
    const t = i / (barCount - 1);
    const x = scope.x + scope.w * t;
    const motion =
      (Math.sin(time * 3.1 + i * 0.83 + drawState.noiseDrifts[7]) +
        Math.cos(time * 1.7 + i * 1.91)) *
      0.5;
    const idle = barFloor + 0.03 * Math.abs(Math.sin(time * 2 + i));
    const barEnergy = idle + energy * (0.35 + 0.65 * Math.abs(motion));
    const barHeight = Math.min(scope.h, Math.max(1, scope.h * barEnergy));
    ctx.fillRect(x - barWidth / 2, centerY - barHeight / 2, barWidth, barHeight);
  }
  ctx.globalAlpha = 1;

  const amplitude = scope.h * (0.012 + energy * 0.46);
  const drawCarrier = (lineWidth: number, alpha: number) => {
    ctx.beginPath();
    for (let i = 0; i < 96; i += 1) {
      const t = i / 95;
      const x = scope.x + scope.w * t;
      const y =
        centerY -
        carrierSample(t, time, drawState.noiseDrifts, energy) * amplitude;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = signal;
    ctx.globalAlpha = alpha;
    ctx.lineWidth = lineWidth;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.stroke();
  };
  drawCarrier(4, state.listening ? 0.2 + energy * 0.24 : 0.1);
  drawCarrier(1.4, state.listening ? 0.55 + energy * 0.45 : 0.35);
  ctx.globalAlpha = 1;

  ctx.font = "8px MechMono, Consolas, monospace";
  ctx.textBaseline = "top";
  ctx.fillStyle = SCOPE_COLORS.amber;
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
}
