import type { ModelDownloadOption } from "./api";
import { setIn } from "./draft";
import type { LangCode } from "./i18n";
import type { AppConfig } from "./types";

const SHERPA_SETUP: Record<LangCode, { mode: string; folder: string }> = {
  en: {
    mode: "streaming_transducer",
    folder: "sherpa-onnx-streaming-zipformer-en-2023-06-26",
  },
  ru: {
    mode: "offline_nemo_transducer",
    folder: "sherpa-onnx-nemo-transducer-giga-am-v3-russian-2025-12-16",
  },
};

/** Catalogued Sherpa install folders — language switches may safely retarget these. */
const KNOWN_SHERPA_FOLDERS = [
  "sherpa-onnx-streaming-zipformer-en-2023-06-26",
  "sherpa-onnx-small-zipformer-ru-2024-09-18",
  "sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16",
  "sherpa-onnx-nemo-transducer-giga-am-v3-russian-2025-12-16",
] as const;

function suggestedModelDir(lang: LangCode): string {
  return `./models/${SHERPA_SETUP[lang].folder}`;
}

function isKnownSuggestedModelDir(path: string): boolean {
  const normalized = path.replace(/\\/g, "/").replace(/\/+$/, "");
  return KNOWN_SHERPA_FOLDERS.some(
    (folder) =>
      normalized === `./models/${folder}` || normalized.endsWith(`/${folder}`),
  );
}

/** Mirrors Rust `mode_supports_hotwords` — transducer modes only. */
export function modeSupportsHotwords(mode: string | undefined | null): boolean {
  return (
    mode === "streaming_transducer" ||
    mode === "offline_transducer" ||
    mode === "offline_nemo_transducer"
  );
}

export function applySherpaModelOption(
  draft: AppConfig,
  option: Pick<ModelDownloadOption, "install_path" | "sherpa_mode">,
): AppConfig {
  let next = setIn(draft, ["stt", "engine"], "sherpa");
  next = setIn(next, ["stt", "sherpa", "model_dir"], option.install_path);
  if (option.sherpa_mode) {
    next = setIn(next, ["stt", "sherpa", "mode"], option.sherpa_mode);
    if (
      option.sherpa_mode === "offline_nemo_ctc" ||
      option.sherpa_mode === "offline_sense_voice"
    ) {
      next = setIn(next, ["stt", "sherpa", "decoding_method"], "greedy_search");
    }
  }
  return next;
}

export function applySherpaLanguageSetup(draft: AppConfig, code: LangCode): AppConfig {
  const setup = SHERPA_SETUP[code];
  let next = setIn(draft, ["language"], code);
  next = setIn(next, ["stt", "language"], code);
  next = setIn(next, ["stt", "sherpa", "language"], code);
  next = setIn(next, ["stt", "engine"], "sherpa");
  next = setIn(next, ["stt", "sherpa", "mode"], setup.mode);
  const current = (next.stt?.sherpa?.model_dir ?? "").trim();
  // Only auto-switch when empty or still on a stock suggested folder —
  // never clobber a custom path just because it lives under ./models/.
  if (!current || isKnownSuggestedModelDir(current)) {
    next = setIn(next, ["stt", "sherpa", "model_dir"], suggestedModelDir(code));
  }
  return next;
}
