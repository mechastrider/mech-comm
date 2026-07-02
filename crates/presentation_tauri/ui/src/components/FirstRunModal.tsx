import { useState } from "react";

import { changeDevice, closeFirstRun, completeFirstRun } from "../api";
import { setIn } from "../draft";
import { useI18n, type Dict } from "../i18n";
import { useModelSuggestions } from "../store";
import type { AppConfig, SttModelStatus, UiSnapshot } from "../types";
import { Modal, ModelPathRow } from "./Modal";

function modelStatusLabel(status: SttModelStatus, t: Dict): string {
  switch (status) {
    case "Checking":
      return t.wiz_model_checking;
    case "Ready":
      return t.wiz_model_ready;
    case "NotInstalled":
      return t.wiz_model_not_installed;
    case "Broken":
      return t.wiz_model_broken;
    default:
      return t.wiz_model_unknown;
  }
}

const SHERPA_MODES = [
  "streaming_transducer",
  "offline_transducer",
  "offline_sense_voice",
];

/// First-run wizard: microphone, STT/VAD model paths, status. FINISH applies the
/// chosen paths and marks setup complete; SKIP/CLOSE just dismisses. Mirrors
/// egui `first_run_wizard_window`.
export function FirstRunModal({ snap }: { snap: UiSnapshot }) {
  const { t } = useI18n();
  const seed = snap.first_run_draft ?? snap.settings_draft;
  const [draft, setDraft] = useState<AppConfig>(() => structuredClone(seed));
  const set = (path: string[], value: unknown) => setDraft((d) => setIn(d, path, value));
  const models = useModelSuggestions();

  const stt = draft.stt ?? {};
  const sherpa = stt.sherpa ?? {};
  const vad = draft.vad ?? {};

  const footer = (
    <>
      <button
        className="btn-physical btn-start"
        onClick={() => completeFirstRun(draft)}
      >
        {t.wiz_finish}
      </button>
      <button className="btn-physical" onClick={() => closeFirstRun()}>
        {t.wiz_skip}
      </button>
    </>
  );

  return (
    <Modal
      title={t.wiz_title}
      subtitle={t.wiz_subtitle}
      onClose={() => closeFirstRun()}
      footer={footer}
    >
      <div className="adv-section">
        <div className="modal-section-heading">{t.wiz_mic_heading}</div>
        <select
          className="selector"
          value={snap.selected_device_id ?? ""}
          onChange={(e) => changeDevice(e.target.value)}
        >
          {snap.devices.length === 0 && (
            <option value="">{t.side_no_devices}</option>
          )}
          {snap.devices.map((d) => (
            <option key={d.id} value={d.id}>
              {d.name}
              {d.is_default ? t.side_default_suffix : ""}
            </option>
          ))}
        </select>
      </div>

      <div className="adv-section">
        <div className="modal-section-heading">{t.wiz_paths_heading}</div>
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
              listId="first-sherpa"
              value={sherpa.model_dir ?? ""}
              suggestions={models.sherpa_folders}
              onChange={(v) => set(["stt", "sherpa", "model_dir"], v)}
            />
          </>
        ) : (
          <ModelPathRow
            label={t.side_vosk_folder}
            listId="first-vosk"
            value={stt.model_path ?? ""}
            suggestions={models.vosk_folders}
            onChange={(v) => set(["stt", "model_path"], v)}
          />
        )}
        <ModelPathRow
          label={t.adv_silero}
          listId="first-vad"
          value={vad.model_path ?? ""}
          suggestions={models.vad_onnx}
          onChange={(v) => set(["vad", "model_path"], v.trim() === "" ? null : v)}
        />
      </div>

      <div className="adv-section">
        <div className="modal-section-heading">{t.wiz_status_heading}</div>
        <div className="row">
          <span>{t.wiz_model_status}</span>
          <span className="val">{modelStatusLabel(snap.stt_model_status, t)}</span>
        </div>
      </div>
    </Modal>
  );
}
