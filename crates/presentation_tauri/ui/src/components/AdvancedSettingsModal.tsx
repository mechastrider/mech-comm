import { useEffect, useState } from "react";

import { applyRiskySettings, cancelAdvancedSettings, listModelDownloads, type ModelDownloadOption } from "../api";
import { setIn, riskyDiffers, numOr, clampInt, clampNum } from "../draft";
import { normalizeLang, useI18n } from "../i18n";
import { applySherpaLanguageSetup, modeSupportsHotwords } from "../sherpaSetup";
import { profileIsLoading, keyboardModeLabel, type AppConfig, type UiSnapshot } from "../types";
import { Modal, Slider } from "./Modal";
import { ModelCatalogPanel } from "./ModelCatalogPanel";

const KB_MODES = ["vk", "scan_code", "scan_code_with_extended"];

/// Advanced Settings modal: edits a local AppConfig draft and applies the risky
/// parameters via apply_risky_settings. Primary surface is language + model
/// catalog (shared with first-run); expert VAD/threads/hotwords are collapsed.
export function AdvancedSettingsModal({ snap }: { snap: UiSnapshot }) {
  const { t } = useI18n();
  const seed = snap.advanced_settings_draft ?? snap.settings_draft;
  const [draft, setDraft] = useState<AppConfig>(() => structuredClone(seed));
  const [downloads, setDownloads] = useState<ModelDownloadOption[]>([]);
  const set = (path: string[], value: unknown) => setDraft((d) => setIn(d, path, value));

  const sherpa = draft.stt?.sherpa ?? {};
  const vad = draft.vad ?? {};
  const kb = draft.keyboard ?? {};
  const lang = normalizeLang(sherpa.language ?? draft.language ?? "en");
  const dirty = riskyDiffers(draft, seed);
  const showHotwords = modeSupportsHotwords(sherpa.mode);

  useEffect(() => {
    listModelDownloads()
      .then(setDownloads)
      .catch((e) => console.error("list_model_downloads failed", e));
  }, []);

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
    setDraft((d) => applySherpaLanguageSetup(d, code));
  };

  const footer = (
    <>
      <button
        className="btn-physical btn-start"
        type="button"
        onClick={() => applyRiskySettings(sanitize(draft))}
        disabled={snap.apply_running || profileIsLoading(snap)}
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
      panelClassName="settings-modal"
    >
      <div className="adv-section">
        <div className="modal-section-heading">{t.adv_stt_heading}</div>
        <div className="adv-row">
          <label>{t.side_language}</label>
          <select
            className="selector"
            value={lang}
            onChange={(e) => setSherpaLanguage(e.target.value)}
          >
            <option value="en">English</option>
            <option value="ru">Русский</option>
          </select>
        </div>
      </div>

      <ModelCatalogPanel
        snap={snap}
        draft={draft}
        lang={lang}
        downloads={downloads}
        setDraft={setDraft}
        listIdPrefix="adv"
        showHeading={false}
      />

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

      <details className="adv-expert">
        <summary className="adv-expert-summary">{t.adv_expert_heading}</summary>
        <div className="adv-expert-body">
          <div className="modal-section-heading">{t.adv_vad_heading}</div>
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

          <div className="modal-section-heading">{t.adv_stt_heading}</div>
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
          {showHotwords && (
            <>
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
          )}
        </div>
      </details>
    </Modal>
  );
}
