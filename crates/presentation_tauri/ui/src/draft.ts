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

const KNOWN_SHERPA_MODES: Record<string, string> = {
  "sherpa-onnx-streaming-zipformer-en-2023-06-26": "streaming_transducer",
  "sherpa-onnx-small-zipformer-ru-2024-09-18": "offline_transducer",
  "sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16": "offline_nemo_ctc",
  "sherpa-onnx-nemo-transducer-giga-am-v3-russian-2025-12-16":
    "offline_nemo_transducer",
};

/** Match backend `infer_sherpa_mode_from_model_dir` for wizard/advanced path edits. */
export function inferSherpaModeFromPath(
  path: string,
  preferred: string | undefined,
): string | undefined {
  const normalized = path.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
  for (const [folder, mode] of Object.entries(KNOWN_SHERPA_MODES)) {
    if (
      normalized === `./models/${folder}` ||
      normalized.endsWith(`/${folder}`)
    ) {
      return mode;
    }
  }
  if (normalized.includes("nemo-ctc") || normalized.includes("ctc-giga-am")) {
    return "offline_nemo_ctc";
  }
  if (
    normalized.includes("nemo-transducer") ||
    normalized.includes("transducer-giga-am")
  ) {
    return "offline_nemo_transducer";
  }
  if (normalized.includes("streaming") && normalized.includes("zipformer")) {
    return "streaming_transducer";
  }
  if (normalized.includes("zipformer")) {
    return "offline_transducer";
  }
  return preferred;
}

export function setSherpaModelDir(draft: AppConfig, modelDir: string): AppConfig {
  let next = setIn(draft, ["stt", "sherpa", "model_dir"], modelDir);
  const mode = inferSherpaModeFromPath(
    modelDir,
    next.stt?.sherpa?.mode,
  );
  if (mode) {
    next = setIn(next, ["stt", "sherpa", "mode"], mode);
    if (mode === "offline_nemo_ctc" || mode === "offline_sense_voice") {
      next = setIn(next, ["stt", "sherpa", "decoding_method"], "greedy_search");
    }
  }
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
