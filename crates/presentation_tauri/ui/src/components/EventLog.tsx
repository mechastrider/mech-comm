import {
  useEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";

import { copyEventLog, persistEventLogFilter, reportSttIssue } from "../api";
import {
  logLineClass,
  PIPELINE_EVENT_TYPE,
  pipelineView,
  stageLight,
  statusIsIdle,
  type EventCategory,
  type EventFilter,
  type UiSnapshot,
} from "../types";
import { AudioScope } from "./AudioScope";

const FILTERS: { key: keyof EventFilter; label: string; cat: EventCategory }[] = [
  { key: "audio", label: "Audio", cat: "Audio" },
  { key: "speech", label: "Speech", cat: "Speech" },
  { key: "stt", label: "STT", cat: "Stt" },
  { key: "command", label: "Cmd", cat: "Command" },
  { key: "error", label: "Err", cat: "Error" },
];

const WAVEFORM_MIN_HEIGHT = 38;
const WAVEFORM_MAX_HEIGHT = 160;
const WAVEFORM_KEYBOARD_STEP = 8;

function clampWaveformHeight(height: number): number {
  return Math.min(WAVEFORM_MAX_HEIGHT, Math.max(WAVEFORM_MIN_HEIGHT, height));
}

function matches(filter: EventFilter, cat: EventCategory): boolean {
  switch (cat) {
    case "Audio":
      return filter.audio;
    case "Speech":
      return filter.speech;
    case "Stt":
      return filter.stt;
    case "Command":
      return filter.command;
    case "Error":
      return filter.error;
  }
}

/// Central event console: category filter toggles, COPY, and the colored,
/// stick-to-bottom log. Mirrors egui `central_panel_events`.
export function EventLog({ snap }: { snap: UiSnapshot }) {
  const bodyRef = useRef<HTMLDivElement>(null);
  const waveformDragRef = useRef<{
    pointerId: number;
    startY: number;
    startHeight: number;
  } | null>(null);
  const [reportedIds, setReportedIds] = useState<ReadonlySet<number>>(
    () => new Set(),
  );
  const [waveformHeight, setWaveformHeight] = useState(WAVEFORM_MIN_HEIGHT);
  const filter = snap.event_filter;
  const idle = statusIsIdle(snap.status);
  const status = pipelineView(snap.status);
  const running = !idle && status.label === "RUNNING";
  const vadLabel =
    snap.stages.vad === "Ok"
      ? "VAD ACTIVE"
      : snap.stages.vad === "Idle"
        ? "VAD READY"
        : "VAD FAULT";

  // Track the newest event id, not just the count: once the ring buffer is full
  // the length stops changing while new lines keep arriving, so keying the
  // auto-scroll on length alone would freeze it exactly when the log is busiest.
  const lastEventId = snap.events.length
    ? snap.events[snap.events.length - 1].id
    : -1;

  useEffect(() => {
    const el = bodyRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [lastEventId, snap.events.length]);

  const toggle = (key: keyof EventFilter) => {
    persistEventLogFilter({ ...filter, [key]: !filter[key] });
  };

  const doCopy = async () => {
    try {
      const text = await copyEventLog();
      await navigator.clipboard.writeText(text);
    } catch (e) {
      console.error("copy failed", e);
    }
  };

  const markSttIssue = (eventId: number) => {
    if (reportedIds.has(eventId)) return;
    setReportedIds((prev) => new Set(prev).add(eventId));
    reportSttIssue(eventId).catch((e) => {
      console.error("STT problem report failed", e);
    });
  };

  const beginWaveformResize = (event: ReactPointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    waveformDragRef.current = {
      pointerId: event.pointerId,
      startY: event.clientY,
      startHeight: waveformHeight,
    };
  };

  const resizeWaveform = (event: ReactPointerEvent<HTMLDivElement>) => {
    const drag = waveformDragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    setWaveformHeight(
      clampWaveformHeight(drag.startHeight + event.clientY - drag.startY),
    );
  };

  const endWaveformResize = (event: ReactPointerEvent<HTMLDivElement>) => {
    const drag = waveformDragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    waveformDragRef.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  const resizeWaveformWithKeyboard = (
    event: ReactKeyboardEvent<HTMLDivElement>,
  ) => {
    let nextHeight: number;
    switch (event.key) {
      case "ArrowUp":
        nextHeight = waveformHeight - WAVEFORM_KEYBOARD_STEP;
        break;
      case "ArrowDown":
        nextHeight = waveformHeight + WAVEFORM_KEYBOARD_STEP;
        break;
      case "Home":
        nextHeight = WAVEFORM_MIN_HEIGHT;
        break;
      case "End":
        nextHeight = WAVEFORM_MAX_HEIGHT;
        break;
      default:
        return;
    }
    event.preventDefault();
    setWaveformHeight(clampWaveformHeight(nextHeight));
  };

  return (
    <section className="console-panel" aria-labelledby="event-log-heading">
      <div className="console-header">
        <div className="console-title-block">
          <span className="eyebrow">LIVE TELEMETRY</span>
          <h2 className="heading" id="event-log-heading">Combat Event Log</h2>
        </div>
        <div className="filter-group" aria-label="Event channels">
          {FILTERS.map((f) => (
            <button
              aria-pressed={filter[f.key]}
              key={f.key}
              className={`filter-toggle ${filter[f.key] ? "active" : ""}`}
              type="button"
              onClick={() => toggle(f.key)}
            >
              {f.label}
            </button>
          ))}
        </div>
        <button
          className="btn-physical copy-button"
          type="button"
          onClick={doCopy}
        >
          Copy
        </button>
      </div>
      <section
        aria-label="Voice input monitor"
        className="voice-monitor"
        id="voice-input-monitor"
        style={{ height: waveformHeight }}
      >
        <span className="monitor-title">VOICE INPUT</span>
        <AudioScope
          level={snap.metrics.audio_level}
          listening={running && snap.stages.mic === "Ok"}
          speaking={snap.stages.vad === "Ok"}
          muted={!snap.voice_input_enabled}
        />
        <span className="monitor-readout level-readout">
          <b>LEVEL</b> {Math.round(snap.metrics.audio_level * 100)}%
        </span>
        <span className="monitor-readout vad-readout">
          <span
            aria-hidden="true"
            className={`light light-${stageLight(snap.stages.vad)}`}
          />
          {vadLabel}
        </span>
        <div
          aria-controls="voice-input-monitor"
          aria-label="Resize waveform panel"
          aria-orientation="horizontal"
          aria-valuemax={WAVEFORM_MAX_HEIGHT}
          aria-valuemin={WAVEFORM_MIN_HEIGHT}
          aria-valuenow={waveformHeight}
          className="waveform-resize-handle"
          role="separator"
          tabIndex={0}
          title="Drag to resize waveform. Double-click to reset."
          onDoubleClick={() => setWaveformHeight(WAVEFORM_MIN_HEIGHT)}
          onKeyDown={resizeWaveformWithKeyboard}
          onLostPointerCapture={() => {
            waveformDragRef.current = null;
          }}
          onPointerCancel={endWaveformResize}
          onPointerDown={beginWaveformResize}
          onPointerMove={resizeWaveform}
          onPointerUp={endWaveformResize}
        />
      </section>
      <div className="console-body" ref={bodyRef} tabIndex={0}>
        {snap.events
          .filter((e) => matches(filter, e.category))
          .map((e) => {
            const reported = reportedIds.has(e.id);
            const canReport =
              !reported &&
              snap.dev_enabled &&
              e.event.type === PIPELINE_EVENT_TYPE.finalText;
            return (
              <div
                key={e.id}
                className={`log-line ${logLineClass(e.category, e.event.type)} ${
                  reported ? "stt-reported" : canReport ? "stt-reportable" : ""
                }`}
                onClick={canReport ? () => markSttIssue(e.id) : undefined}
                onKeyDown={
                  canReport
                    ? (keyEvent) => {
                        if (keyEvent.key === "Enter" || keyEvent.key === " ") {
                          keyEvent.preventDefault();
                          markSttIssue(e.id);
                        }
                      }
                    : undefined
                }
                role={canReport ? "button" : undefined}
                tabIndex={canReport ? 0 : undefined}
                title={
                  reported
                    ? "STT problem report saved"
                    : canReport
                      ? "Click to save an STT problem report"
                      : undefined
                }
              >
                {(canReport || reported) && (
                  <span
                    className={`stt-issue-marker${reported ? " stt-issue-marker--saved" : ""}`}
                    aria-hidden="true"
                  >
                    {reported ? "✓" : "!"}
                  </span>
                )}
                {e.formatted}
              </div>
            );
          })}
        {snap.events.length === 0 && (
          <div className="console-empty">
            <span>NO SIGNAL TRAFFIC</span>
            <small>Start comms to receive pipeline events</small>
          </div>
        )}
      </div>
    </section>
  );
}
