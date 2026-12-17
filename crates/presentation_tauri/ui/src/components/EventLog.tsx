import { useRelay } from "./CommRelay";
import {
  useEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";

import { copyEventLog, persistEventLogFilter, reportSttIssue } from "../api";
import { useI18n, type Dict } from "../i18n";
import {
  logLineClass,
  PIPELINE_EVENT_TYPE,
  stageLight,
  statusIsRunning,
  type EventCategory,
  type EventFilter,
  type UiSnapshot,
} from "../types";
import { AudioScope } from "./AudioScope";
import { CopyIcon, IconButton } from "./IconButton";

const FILTERS: {
  key: keyof EventFilter;
  label: (t: Dict) => string;
  cat: EventCategory;
}[] = [
  { key: "audio", label: (t) => t.log_filter_audio, cat: "Audio" },
  { key: "speech", label: (t) => t.log_filter_speech, cat: "Speech" },
  { key: "stt", label: (t) => t.log_filter_stt, cat: "Stt" },
  { key: "command", label: (t) => t.log_filter_cmd, cat: "Command" },
  { key: "error", label: (t) => t.log_filter_err, cat: "Error" },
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
  const { t } = useI18n();
  const { entries, label, reason } = useRelay();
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
  const running = statusIsRunning(snap.status);
  const vadLabel =
    snap.stages.vad === "Ok"
      ? t.log_vad_active
      : snap.stages.vad === "Idle"
        ? t.log_vad_ready
        : t.log_vad_fault;

  // Track the newest event id, not just the count: once the ring buffer is full
  // the length stops changing while new lines keep arriving, so keying the
  // auto-scroll on length alone would freeze it exactly when the log is busiest.
  const lastEventId = snap.events.length
    ? snap.events[snap.events.length - 1].id
    : -1;

  const lastDialogueState = entries.get(lastEventId)?.state;
  useEffect(() => {
    const el = bodyRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [lastEventId, lastDialogueState, snap.events.length]);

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
    <section
      className="console-panel"
      aria-labelledby="event-log-heading"
      data-tour="event-log"
    >
      <div className="console-header">
        <div className="console-title-block">
          <span className="eyebrow">{t.log_eyebrow}</span>
          <h2 className="heading" id="event-log-heading">{t.log_title}</h2>
        </div>
        <div className="filter-group" aria-label={t.log_channels_aria}>
          {FILTERS.map((f) => (
            <button
              aria-pressed={filter[f.key]}
              key={f.key}
              className={`filter-toggle ${filter[f.key] ? "active" : ""}`}
              type="button"
              onClick={() => toggle(f.key)}
            >
              {f.label(t)}
            </button>
          ))}
        </div>
        <IconButton
          className="copy-button"
          label={t.log_copy}
          onClick={doCopy}
        >
          <CopyIcon />
        </IconButton>
      </div>
      <section
        aria-label={t.log_monitor_aria}
        className="voice-monitor"
        data-tour="voice-monitor"
        id="voice-input-monitor"
        style={{ height: waveformHeight }}
      >
        <span className="monitor-title">{t.log_voice_input}</span>
        <AudioScope
          level={snap.metrics.audio_level}
          listening={running && snap.stages.mic === "Ok"}
          speaking={snap.stages.vad === "Ok"}
          muted={!snap.voice_input_enabled}
        />
        <span className="monitor-readout level-readout">
          <b>{t.log_level}</b> {Math.round(snap.metrics.audio_level * 100)}%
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
          aria-label={t.log_resize_aria}
          aria-orientation="horizontal"
          aria-valuemax={WAVEFORM_MAX_HEIGHT}
          aria-valuemin={WAVEFORM_MIN_HEIGHT}
          aria-valuenow={waveformHeight}
          className="waveform-resize-handle"
          role="separator"
          tabIndex={0}
          title={t.log_resize_hover}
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
          .filter((e) => matches(filter, entries.has(e.id) ? "Command" : e.category))
          .map((e) => {
            const dialogue = entries.get(e.id);
            const reported = reportedIds.has(e.id);
            const canReport =
              !reported &&
              snap.dev_enabled &&
              e.event.type === PIPELINE_EVENT_TYPE.finalText;
            return (
              <div
                key={e.id}
                className={`log-line ${dialogue ? "log-dialogue" : logLineClass(e.category, e.event.type)} ${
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
                    ? t.log_report_saved
                    : canReport
                      ? t.log_report_hint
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
                {dialogue ? (
                  <>
                    <b>🎙 {dialogue.name || "CommRelay"}</b>{" "}
                    {dialogue.heard_name && (
                      <span className="log-event">
                        {t.relay.heardName.replace("{name}", () => dialogue.heard_name!)} ·{" "}
                      </span>
                    )}
                    {dialogue.text}
                    <span className={dialogue.error ? "log-error" : dialogue.state === "accepted" ? "log-cmd" : "log-event"}>
                      {" · "}{label(dialogue.state)}
                      {dialogue.error && " · " + reason(dialogue.error)}
                    </span>
                  </>
                ) : e.formatted}
              </div>
            );
          })}
        {snap.events.length === 0 && (
          <div className="console-empty">
            <span>{t.log_empty}</span>
            <small>{t.log_empty_hint}</small>
          </div>
        )}
      </div>
    </section>
  );
}
