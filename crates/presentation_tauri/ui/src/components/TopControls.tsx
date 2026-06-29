import { useEffect, useRef, useState } from "react";

import { startListening, stopListening, toggleVoiceInput } from "../api";
import {
  pipelineView,
  stageHover,
  stageLight,
  statusIsIdle,
  type UiSnapshot,
} from "../types";
import { Indicator } from "./Lamp";

/// Primary communications controls and the compact signal-chain indicators.
export function TopControls({ snap }: { snap: UiSnapshot }) {
  const idle = statusIsIdle(snap.status);
  const status = pipelineView(snap.status);
  const [commsPending, setCommsPending] = useState(false);
  const pendingStart = useRef(false);

  useEffect(() => {
    if (!commsPending) return;
    const completed = pendingStart.current
      ? !statusIsIdle(snap.status)
      : idle;
    if (completed) setCommsPending(false);
  }, [commsPending, idle, snap.status]);

  const toggleComms = async () => {
    if (commsPending) return;
    pendingStart.current = idle;
    setCommsPending(true);
    try {
      await (idle ? startListening() : stopListening());
    } catch (error) {
      console.error("toggle comms failed", error);
      setCommsPending(false);
    }
  };

  const commsAction = commsPending
    ? idle
      ? "STARTING…"
      : "STOPPING…"
    : idle
      ? "START COMMS"
      : "STOP COMMS";

  return (
    <header className="top-bar" aria-label="Communication controls">
      <div className="brand-lockup">
        <span className="brand-kicker">MCC / RCB-09</span>
        <h1 className="brand-name">
          MECH-<span>COMM</span>
        </h1>
        <span className="brand-sub">COMBAT VOICE LINK</span>
      </div>

      <div className="primary-actions">
        <button
          aria-busy={commsPending}
          aria-pressed={!idle}
          className={`btn-physical compound-control comms-control ${idle ? "btn-start" : "btn-stop"}`}
          disabled={commsPending}
          type="button"
          title={commsPending ? "Communication pipeline is changing state." : status.hover}
          onClick={toggleComms}
        >
          <span className="action-label">{commsAction}</span>
          <span className="control-state">
            <span
              aria-hidden="true"
              className={`light light-${commsPending ? "yellow" : status.light}`}
            />
            {commsPending ? "PLEASE WAIT" : status.label}
          </span>
        </button>

        <button
          aria-pressed={snap.voice_input_enabled}
          className={`btn-physical compound-control voice-control ${snap.voice_input_enabled ? "armed" : "muted"}`}
          title="Toggle whether recognized voice commands are sent to the game."
          type="button"
          onClick={() => toggleVoiceInput()}
        >
          <span className="action-label">
            {snap.voice_input_enabled ? "VOICE ARMED" : "VOICE MUTED"}
          </span>
          <span className="control-state">
            <span
              aria-hidden="true"
              className={`light light-${snap.voice_input_enabled ? "green" : "yellow"}`}
            />
            {snap.voice_input_enabled ? "OUTPUT ENABLED" : "OUTPUT BLOCKED"}
          </span>
        </button>
      </div>

      <section className="stage-cluster" aria-label="Signal chain status">
        <span className="control-label">SYSTEM PIPELINE</span>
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
            label="KEY"
            title={stageHover(snap.stages.input, "Command to keyboard / game input.")}
          />
        </div>
      </section>
    </header>
  );
}
