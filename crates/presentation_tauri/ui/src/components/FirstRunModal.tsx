import { useState } from "react";

import { changeDevice, closeFirstRun, completeFirstRun } from "../api";
import { setIn } from "../draft";
import { useModelSuggestions } from "../store";
import type { AppConfig, UiSnapshot } from "../types";
import { Modal, ModelPathRow } from "./Modal";

const SHERPA_MODES = [
  "streaming_transducer",
  "offline_transducer",
  "offline_sense_voice",
];

/// First-run wizard: microphone, STT/VAD model paths, status. FINISH applies the
/// chosen paths and marks setup complete; SKIP/CLOSE just dismisses. Mirrors
/// egui `first_run_wizard_window`.
export function FirstRunModal({ snap }: { snap: UiSnapshot }) {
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
        FINISH
      </button>
      <button className="btn-physical" onClick={() => closeFirstRun()}>
        SKIP
      </button>
    </>
  );

  return (
    <Modal
      title="WELCOME TO MECH-COMM"
      subtitle="Quick setup: microphone, STT folder, and Silero VAD ONNX."
      onClose={() => closeFirstRun()}
      footer={footer}
    >
      <div className="adv-section">
        <div className="modal-section-heading">MICROPHONE</div>
        <select
          className="selector"
          value={snap.selected_device_id ?? ""}
          onChange={(e) => changeDevice(e.target.value)}
        >
          {snap.devices.length === 0 && <option value="">(no devices)</option>}
          {snap.devices.map((d) => (
            <option key={d.id} value={d.id}>
              {d.name}
              {d.is_default ? " (default)" : ""}
            </option>
          ))}
        </select>
      </div>

      <div className="adv-section">
        <div className="modal-section-heading">MODEL PATHS</div>
        <div className="adv-row">
          <label>Engine</label>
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
              <label>Mode</label>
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
              label="Sherpa dir"
              listId="first-sherpa"
              value={sherpa.model_dir ?? ""}
              suggestions={models.sherpa_folders}
              onChange={(v) => set(["stt", "sherpa", "model_dir"], v)}
            />
          </>
        ) : (
          <ModelPathRow
            label="Vosk folder"
            listId="first-vosk"
            value={stt.model_path ?? ""}
            suggestions={models.vosk_folders}
            onChange={(v) => set(["stt", "model_path"], v)}
          />
        )}
        <ModelPathRow
          label="Silero ONNX"
          listId="first-vad"
          value={vad.model_path ?? ""}
          suggestions={models.vad_onnx}
          onChange={(v) => set(["vad", "model_path"], v.trim() === "" ? null : v)}
        />
      </div>

      <div className="adv-section">
        <div className="modal-section-heading">STATUS</div>
        <div className="row">
          <span>Model status</span>
          <span className="val">{snap.stt_model_status}</span>
        </div>
      </div>
    </Modal>
  );
}
