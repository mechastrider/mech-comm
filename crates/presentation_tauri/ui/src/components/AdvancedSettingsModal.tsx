import { useState } from "react";

import { applyRiskySettings, cancelAdvancedSettings } from "../api";
import { setIn, setSherpaModelDir, riskyDiffers, numOr, clampInt, clampNum } from "../draft";
import { normalizeLang, useI18n, type LangCode } from "../i18n";
import { useModelSuggestions } from "../store";
import { keyboardModeLabel, type AppConfig, type UiSnapshot } from "../types";
import { Modal, ModelPathRow, Slider } from "./Modal";

const KB_MODES = ["vk", "scan_code", "scan_code_with_extended"];

const SHERPA_MODE_BY_LANG: Record<LangCode, string> = {
  en: "streaming_transducer",
  ru: "offline_transducer",
};

function alignSherpaModeForLanguage(draft: AppConfig, language: string): AppConfig {
  const lang = normalizeLang(language);
  return setIn(draft, ["stt", "sherpa", "mode"], SHERPA_MODE_BY_LANG[lang]);
}

/// Advanced Settings modal: edits a local AppConfig draft and applies the risky
/// parameters via apply_risky_settings. Mirrors egui `advanced_settings_window`.
export function AdvancedSettingsModal({ snap }: { snap: UiSnapshot }) {
  const { t } = useI18n();
  const seed = snap.advanced_settings_draft ?? snap.settings_draft;
  const [draft, setDraft] = useState<AppConfig>(() => structuredClone(seed));
  const set = (path: string[], value: unknown) => setDraft((d) => setIn(d, path, value));
  const models = useModelSuggestions();

  const stt = draft.stt ?? {};
  const sherpa = stt.sherpa ?? {};
  const vad = draft.vad ?? {};
  const audio = draft.audio ?? {};
  const kb = draft.keyboard ?? {};
  const dirty = riskyDiffers(draft, seed);

  const sanitize = (d: AppConfig): AppConfig => {
    const out = structuredClone(d);
    out.stt.engine = "sherpa";
    if (out.stt?.sherpa) {
      out.stt.sherpa.num_threads = clampInt(out.stt.sherpa.num_threads, 1, 16, 1);
      out.stt.sherpa.hotwords_score = clampNum(
        out.stt.sherpa.hotwords_score,
        0,
        20,
        0,
      );
      const mode = out.stt.sherpa.mode;
      if (
        (mode === "offline_nemo_ctc" || mode === "offline_sense_voice") &&
        out.stt.sherpa.decoding_method !== "greedy_search"
      ) {
        out.stt.sherpa.decoding_method = "greedy_search";
      }
    }
    return out;
  };

  const setSherpaLanguage = (language: string) => {
    const code = normalizeLang(language);
    setDraft((d) => {
      let next = setIn(d, ["language"], code);
      next = setIn(next, ["stt", "language"], code);
      next = setIn(next, ["stt", "sherpa", "language"], code);
      return alignSherpaModeForLanguage(next, code);
    });
  };

  const footer = (
    <>
      <button
        className="btn-physical btn-start"
        type="button"
        onClick={() => applyRiskySettings(sanitize(draft))}
      >
        {t.adv_apply}
      </button>
      <button
        className="btn-physical btn-stop"
        type="button"
        onClick={() => cancelAdvancedSettings()}
      >
        {t.adv_cancel}
      </button>
      {snap.apply_running && (
        <span className="apply-status">{t.side_applying}</span>
      )}
      {dirty && <span className="dirty-warn">{t.adv_dirty}</span>}
    </>
  );

  return (
    <Modal
      title={t.adv_title}
      subtitle={t.adv_subtitle}
      onClose={() => cancelAdvancedSettings()}
      footer={footer}
    >
      <div className="adv-section">
        <div className="modal-section-heading">{t.adv_stt_heading}</div>
        <div className="adv-row">
          <label>{t.side_language}</label>
          <select
            className="selector"
            value={normalizeLang(sherpa.language ?? draft.language ?? "en")}
            onChange={(e) => setSherpaLanguage(e.target.value)}
          >
            <option value="en">English</option>
            <option value="ru">Русский</option>
          </select>
        </div>
        <div className="adv-row">
          <label>{t.side_mode}</label>
          <span className="val">{sherpa.mode ?? SHERPA_MODE_BY_LANG.en}</span>
        </div>
        <ModelPathRow
          label={t.side_sherpa_dir}
          listId="adv-sherpa"
          value={sherpa.model_dir ?? ""}
          suggestions={models.sherpa_folders}
          onChange={(v) => setDraft((d) => setSherpaModelDir(d, v))}
        />
        <div className="adv-row">
          <label>{t.adv_threads}</label>
          <input
            className="adv-text"
            type="number"
            min={1}
            max={16}
            value={sherpa.num_threads ?? 1}
            onChange={(e) =>
              set(
                ["stt", "sherpa", "num_threads"],
                numOr(e.target.value, sherpa.num_threads ?? 1),
              )
            }
          />
        </div>
        <div className="adv-row">
          <label>{t.adv_decoding}</label>
          <input
            className="adv-text"
            value={sherpa.decoding_method ?? ""}
            onChange={(e) =>
              set(["stt", "sherpa", "decoding_method"], e.target.value)
            }
          />
        </div>
        <div className="adv-row">
          <label>{t.side_hotwords_mode}</label>
          <select
            className="selector"
            value={sherpa.hotwords_mode ?? "words"}
            onChange={(e) =>
              set(["stt", "sherpa", "hotwords_mode"], e.target.value)
            }
          >
            <option value="phrases">phrases</option>
            <option value="words">words</option>
          </select>
        </div>
        <div className="adv-row">
          <label>{t.side_hotwords_score}</label>
          <input
            className="adv-text"
            type="number"
            step={0.05}
            min={0}
            max={20}
            value={sherpa.hotwords_score ?? 0}
            onChange={(e) =>
              set(
                ["stt", "sherpa", "hotwords_score"],
                numOr(e.target.value, sherpa.hotwords_score ?? 0),
              )
            }
          />
        </div>
      </div>

      <div className="adv-section">
        <div className="modal-section-heading">{t.adv_vad_heading}</div>
        <ModelPathRow
          label={t.adv_silero}
          listId="adv-vad"
          value={vad.model_path ?? ""}
          suggestions={models.vad_onnx}
          onChange={(v) => set(["vad", "model_path"], v.trim() === "" ? null : v)}
        />
        <Slider
          label={t.adv_threshold}
          value={vad.threshold ?? 0.5}
          min={0}
          max={1}
          step={0.01}
          onChange={(v) => set(["vad", "threshold"], v)}
        />
        <Slider
          label={t.adv_pre_buffer}
          value={vad.pre_buffer_ms ?? 0}
          min={0}
          max={2000}
          onChange={(v) => set(["vad", "pre_buffer_ms"], v)}
        />
        <Slider
          label={t.adv_min_speech}
          value={vad.min_speech_ms ?? 0}
          min={0}
          max={2000}
          onChange={(v) => set(["vad", "min_speech_ms"], v)}
        />
        <Slider
          label={t.adv_min_silence}
          value={vad.min_silence_ms ?? 0}
          min={0}
          max={3000}
          onChange={(v) => set(["vad", "min_silence_ms"], v)}
        />
      </div>

      <div className="adv-section">
        <div className="modal-section-heading">{t.adv_audio_heading}</div>
        <Slider
          label="sample_rate"
          value={audio.sample_rate ?? 16000}
          min={8000}
          max={48000}
          step={1000}
          onChange={(v) => set(["audio", "sample_rate"], v)}
        />
        <Slider
          label="channels"
          value={audio.channels ?? 1}
          min={1}
          max={2}
          onChange={(v) => set(["audio", "channels"], v)}
        />
        <Slider
          label="frame_ms"
          value={audio.frame_ms ?? 30}
          min={10}
          max={100}
          onChange={(v) => set(["audio", "frame_ms"], v)}
        />
      </div>

      <div className="adv-section">
        <div className="modal-section-heading">{t.adv_kb_heading}</div>
        <div className="adv-row">
          <label>{t.side_mode}</label>
          <select
            className="selector"
            value={kb.mode ?? "scan_code_with_extended"}
            onChange={(e) => set(["keyboard", "mode"], e.target.value)}
          >
            {KB_MODES.map((m) => (
              <option key={m} value={m}>
                {keyboardModeLabel(m)}
              </option>
            ))}
          </select>
        </div>
        <Slider
          label={t.adv_delay}
          value={kb.default_delay_ms ?? 0}
          min={0}
          max={500}
          onChange={(v) => set(["keyboard", "default_delay_ms"], v)}
        />
      </div>
    </Modal>
  );
}
