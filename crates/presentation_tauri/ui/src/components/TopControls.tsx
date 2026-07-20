import { useEffect, useRef, useState } from "react";

import { startListening, stopListening, toggleVoiceInput } from "../api";
import { useI18n } from "../i18n";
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
  const { t } = useI18n();
  const idle = statusIsIdle(snap.status);
  const status = pipelineView(snap.status, t);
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
      ? t.top_starting
      : t.top_stopping
    : idle
      ? t.top_start
      : t.top_stop;

  return (
    <header className="top-bar" aria-label={t.top_aria}>
      <div className="brand-lockup">
        <span className="brand-kicker">MCC / RCB-09</span>
        <h1 className="brand-name">
          MECH-<span>COMM</span>
        </h1>
        <span className="brand-sub">{t.top_brand_sub}</span>
      </div>

      <div className="primary-actions">
        <button
          aria-busy={commsPending}
          aria-pressed={!idle}
          className={`btn-physical compound-control comms-control ${idle ? "btn-start" : "btn-stop"}`}
          data-tour="start-comms"
          disabled={commsPending}
          type="button"
          title={commsPending ? t.top_pending_hover : status.hover}
          onClick={toggleComms}
        >
          <span className="action-label">{commsAction}</span>
          <span className="control-state">
            <span
              aria-hidden="true"
              className={`light light-${commsPending ? "yellow" : status.light}`}
            />
            {commsPending ? t.top_wait : status.label}
          </span>
        </button>

        <button
          aria-pressed={snap.voice_input_enabled}
          className={`btn-physical compound-control voice-control ${snap.voice_input_enabled ? "armed" : "muted"}`}
          title={t.top_voice_hover}
          type="button"
          onClick={() => toggleVoiceInput()}
        >
          <span className="action-label">
            {snap.voice_input_enabled ? t.top_voice_armed : t.top_voice_muted}
          </span>
          <span className="control-state">
            <span
              aria-hidden="true"
              className={`light light-${snap.voice_input_enabled ? "green" : "yellow"}`}
            />
            {snap.voice_input_enabled ? t.top_output_enabled : t.top_output_blocked}
          </span>
        </button>
      </div>

      <section className="stage-cluster" aria-label={t.top_chain_aria}>
        <span className="control-label">{t.top_pipeline}</span>
        <div className="stages-row">
          <Indicator
            light={stageLight(snap.stages.mic)}
            label={t.top_stage_mic}
            title={stageHover(snap.stages.mic, t.top_hover_mic, t)}
          />
          <Indicator
            light={stageLight(snap.stages.vad)}
            label={t.top_stage_vad}
            title={stageHover(snap.stages.vad, t.top_hover_vad, t)}
          />
          <Indicator
            light={stageLight(snap.stages.stt)}
            label={t.top_stage_stt}
            title={stageHover(snap.stages.stt, t.top_hover_stt, t)}
          />
          <Indicator
            light={stageLight(snap.stages.input)}
            label={t.top_stage_key}
            title={stageHover(snap.stages.input, t.top_hover_key, t)}
          />
        </div>
      </section>
    </header>
  );
}
