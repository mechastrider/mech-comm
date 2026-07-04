import { useState } from "react";

import { applyRiskySettings, cancelAdvancedSettings } from "../api";
import { setIn, riskyDiffers, numOr, clampInt, clampNum } from "../draft";
import { useI18n } from "../i18n";
import { useModelSuggestions } from "../store";
import { keyboardModeLabel, type AppConfig, type UiSnapshot } from "../types";
import { Modal, ModelPathRow, Slider } from "./Modal";

const KB_MODES = ["vk", "scan_code", "scan_code_with_extended"];
const SHERPA_MODES = [
  "streaming_transducer",
  "offline_transducer",
  "offline_sense_voice",
];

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
  // Compare against the baseline the modal opened with, not the live active
  // config, so the warning reflects the operator's own edits.
  const dirty = riskyDiffers(draft, seed);

  // Clamp risky numeric fields to their valid ranges before applying.
  const sanitize = (d: AppConfig): AppConfig => {
    const out = structuredClone(d);
    if (out.stt?.sherpa) {
      out.stt.sherpa.num_threads = clampInt(out.stt.sherpa.num_threads, 1, 16, 1);
      out.stt.sherpa.hotwords_score = clampNum(
        out.stt.sherpa.hotwords_score,
        0,
        20,
        0,
      );
    }
    return out;
  };

  const footer = (
    <>
      <button
        className="btn-physical btn-start"
        onClick={() => applyRiskySettings(sanitize(draft))}
      >
        {t.adv_apply}
      </button>
      <button
        className="btn-physical btn-stop"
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
          <label>{t.side_engine}</label>
          <select
            className="selector"
            value={stt.engine ?? "vosk"}
            onChange={(e) => set(["stt", "engine"], e.target.value)}
          >
            <option value="vosk">vosk</option>
            <option value="sherpa">sherpa</option>
          </select>
        </div>
        {stt.engine === "sherpa" ? (
          <>
            <div className="adv-row">
              <label>{t.side_mode}</label>
              <select
                className="selector"
                value={sherpa.mode ?? SHERPA_MODES[0]}
                onChange={(e) => set(["stt", "sherpa", "mode"], e.target.value)}
              >
                {SHERPA_MODES.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
            </div>
            <ModelPathRow
              label={t.side_sherpa_dir}
              listId="adv-sherpa"
              value={sherpa.model_dir ?? ""}
              suggestions={models.sherpa_folders}
              onChange={(v) => set(["stt", "sherpa", "model_dir"], v)}
            />
            <div className="adv-row">
              <label>{t.side_language}</label>
              <input
                className="adv-text"
                value={sherpa.language ?? ""}
                onChange={(e) => set(["stt", "sherpa", "language"], e.target.value)}
              />
            </div>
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
          </>
        ) : (
          <>
            <ModelPathRow
              label={t.side_vosk_folder}
              listId="adv-vosk"
              value={stt.model_path ?? ""}
              suggestions={models.vosk_folders}
              onChange={(v) => set(["stt", "model_path"], v)}
            />
            <div className="adv-row">
              <label>{t.side_language}</label>
              <input
                className="adv-text"
                value={stt.language ?? ""}
                onChange={(e) => set(["stt", "language"], e.target.value)}
              />
            </div>
          </>
        )}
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
