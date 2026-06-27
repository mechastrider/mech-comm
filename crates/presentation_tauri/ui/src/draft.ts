import type { AppConfig } from "./types";

/// Immutable nested setter: returns a deep-ish clone of `obj` with `path` set to
/// `value`. Used to edit a modal's local AppConfig draft without mutating state.
export function setIn(obj: AppConfig, path: string[], value: unknown): AppConfig {
  const next: AppConfig = { ...obj };
  let cur: Record<string, any> = next;
  for (let i = 0; i < path.length - 1; i++) {
    cur[path[i]] = { ...(cur[path[i]] ?? {}) };
    cur = cur[path[i]];
  }
  cur[path[path.length - 1]] = value;
  return next;
}

/// Parse a numeric `<input>` value, falling back to `fallback` for empty or
/// non-finite entries (e.g. "", "-", "1e" while typing) so a `NaN` never lands
/// in a config draft. Does not clamp — bounds are enforced on save.
export function numOr(raw: string, fallback: number): number {
  const n = Number(raw);
  return raw.trim() === "" || !Number.isFinite(n) ? fallback : n;
}

/// Clamp a finite number into `[min, max]`, returning `fallback` if not finite.
export function clampNum(
  value: number,
  min: number,
  max: number,
  fallback: number,
): number {
  if (!Number.isFinite(value)) return fallback;
  return Math.min(max, Math.max(min, value));
}

/// Clamp and round to an integer in `[min, max]`.
export function clampInt(
  value: number,
  min: number,
  max: number,
  fallback: number,
): number {
  return Math.round(clampNum(value, min, max, fallback));
}

/// Risky parts that an Advanced Settings apply touches; used for the
/// "Unsaved risky changes" warning (approximates settings_policy::risky_parts_differ).
export function riskyDiffers(draft: AppConfig, active: AppConfig): boolean {
  const pick = (c: AppConfig) =>
    JSON.stringify({
      stt: c.stt,
      vad: c.vad,
      audio: c.audio,
      keyboard: c.keyboard,
    });
  return pick(draft) !== pick(active);
}
