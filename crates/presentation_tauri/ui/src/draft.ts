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
