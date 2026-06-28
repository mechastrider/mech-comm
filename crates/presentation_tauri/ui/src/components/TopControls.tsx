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
    <header className="top-bar" aria-label="Communication controls">
      <div className="top-bar-primary">
        <div className="brand-lockup">
          <span className="brand-kicker">MCC / 01</span>
          <h1 className="brand-name">MECH-COMM</h1>
          <span className="brand-sub">COMBAT VOICE LINK</span>
        </div>

        <div className="control-bank comms-bank">
          <span className="control-label">COMMS LINK</span>
          <div className="control-row">
            <button
              className={`btn-physical command-toggle ${idle ? "btn-start" : "btn-stop"}`}
              type="button"
              onClick={() => (idle ? startListening() : stopListening())}
            >
              {idle ? "START" : "STOP"}
            </button>
            <Indicator light={status.light} label={status.label} title={status.hover} />
          </div>
        </div>

        <div className="scope-module">
          <span className="control-label">VOICE CARRIER</span>
          <AudioScope
            level={snap.metrics.audio_level}
            listening={running && snap.stages.mic === "Ok"}
            speaking={snap.stages.vad === "Ok"}
            muted={!snap.voice_input_enabled}
          />
        </div>

        <div className="control-bank gate-bank">
          <span className="control-label">COMMAND OUTPUT</span>
          <button
            aria-pressed={snap.voice_input_enabled}
            className={`btn-physical channel-gate ${snap.voice_input_enabled ? "armed" : "muted"}`}
            title="Toggle whether recognized voice commands are sent to the game."
            type="button"
            onClick={() => toggleVoiceInput()}
          >
            <span
              aria-hidden="true"
              className={`light light-${snap.voice_input_enabled ? "green" : "yellow"}`}
            />
            {snap.voice_input_enabled ? "ARMED" : "MUTED"}
          </button>
        </div>

        <div className="control-bank utility-bank">
          <span className="control-label">AUX</span>
          <button
            className="btn-physical btn-amber obs-button"
            type="button"
            title="OBS Custom Browser Dock settings"
            onClick={() => setObsOpen(true)}
          >
            OBS
          </button>
        </div>
      </div>

      <div className="pipeline-rail" aria-label="Signal chain status">
        <span className="rail-label">SIGNAL CHAIN</span>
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
        <span className="rail-end" aria-hidden="true">GAME LINK</span>
      </div>
      {obsOpen && <ObsDockModal snap={snap} onClose={() => setObsOpen(false)} />}
    </header>
  );
}
