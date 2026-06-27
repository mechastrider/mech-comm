import { useState } from "react";

import { startListening, stopListening, toggleVoiceInput } from "../api";
import { pipelineView, stageHover, stageLight, statusIsIdle, type UiSnapshot } from "../types";
import { AudioScope } from "./AudioScope";
import { Indicator } from "./Lamp";
import { ObsDockModal } from "./ObsDockModal";

/// Top control row: brand, Start/Stop, pipeline status lamp, voice-gate toggle,
/// and the MIC/VAD/STT/INP stage indicators. Mirrors egui `top_panel_controls`.
export function TopControls({ snap }: { snap: UiSnapshot }) {
  const [obsOpen, setObsOpen] = useState(false);
  const idle = statusIsIdle(snap.status);
  const status = pipelineView(snap.status);
  const running = !idle && status.label === "RUNNING";

  return (
    <div className="top-bar">
      <div className="brand-lockup">
        <span className="brand-name">MECH-COMM</span>
        <span className="brand-sub">COMBAT VOICE LINK</span>
      </div>

      <button
        className={`btn-physical ${idle ? "btn-start" : "btn-stop"}`}
        onClick={() => (idle ? startListening() : stopListening())}
      >
        {idle ? "START COMMS" : "STOP COMMS"}
      </button>

      <Indicator light={status.light} label={status.label} title={status.hover} />

      <AudioScope
        level={snap.metrics.audio_level}
        listening={running && snap.stages.mic === "Ok"}
        speaking={snap.stages.vad === "Ok"}
        muted={!snap.voice_input_enabled}
      />

      <button
        className={`btn-physical channel-gate ${snap.voice_input_enabled ? "armed" : "muted"}`}
        title="Toggle whether recognized voice commands are sent to the game."
        onClick={() => toggleVoiceInput()}
      >
        <span
          className={`light light-${snap.voice_input_enabled ? "green" : "yellow"}`}
        />
        {snap.voice_input_enabled ? "VOICE ARMED" : "MUTED"}
      </button>

      <button
        className="btn-physical btn-amber"
        type="button"
        title="OBS Custom Browser Dock settings"
        onClick={() => setObsOpen(true)}
      >
        OBS
      </button>

      <div className="stages-row">
        <Indicator
          light={stageLight(snap.stages.mic)}
          label="MIC"
          title={stageHover(snap.stages.mic, "Microphone / audio capture.")}
        />
        <Indicator
          light={stageLight(snap.stages.vad)}
          label="VAD"
          title={stageHover(snap.stages.vad, "Voice activity detection.")}
        />
        <Indicator
          light={stageLight(snap.stages.stt)}
          label="STT"
          title={stageHover(snap.stages.stt, "Speech-to-text recognition.")}
        />
        <Indicator
          light={stageLight(snap.stages.input)}
          label="INP"
          title={stageHover(snap.stages.input, "Command to keyboard / game input.")}
        />
      </div>
      {obsOpen && <ObsDockModal snap={snap} onClose={() => setObsOpen(false)} />}
    </div>
  );
}
