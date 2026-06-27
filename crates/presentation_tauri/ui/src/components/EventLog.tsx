import { useEffect, useRef } from "react";

import { copyEventLog, persistEventLogFilter, reportSttIssue } from "../api";
import {
  logLineClass,
  type EventCategory,
  type EventFilter,
  type UiSnapshot,
} from "../types";

const FILTERS: { key: keyof EventFilter; label: string; cat: EventCategory }[] = [
  { key: "audio", label: "Audio", cat: "Audio" },
  { key: "speech", label: "Speech", cat: "Speech" },
  { key: "stt", label: "STT", cat: "Stt" },
  { key: "command", label: "Cmd", cat: "Command" },
  { key: "error", label: "Err", cat: "Error" },
];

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
  const filter = snap.event_filter;

  useEffect(() => {
    const el = bodyRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [snap.events.length]);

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

  return (
    <div className="console-panel">
      <div className="console-header">
        <span className="heading">Event Log</span>
        {FILTERS.map((f) => (
          <span
            key={f.key}
            className={`filter-toggle ${filter[f.key] ? "active" : ""}`}
            onClick={() => toggle(f.key)}
          >
            {f.label}
          </span>
        ))}
        <span style={{ flex: 1 }} />
        <button
          className="btn-physical"
          style={{ padding: "2px 10px", fontSize: "10px" }}
          onClick={doCopy}
        >
          Copy
        </button>
      </div>
      <div className="console-body" ref={bodyRef}>
        {snap.events
          .filter((e) => matches(filter, e.category))
          .map((e) => {
            const canReport = snap.dev_enabled && e.event.type === "FinalText";
            return (
              <div
                key={e.id}
                className={`log-line ${logLineClass(e.category, e.event.type)}`}
              >
                {canReport && (
                  <button
                    className="stt-issue-btn"
                    title="Mark STT issue"
                    onClick={() => reportSttIssue(e.id)}
                  >
                    !
                  </button>
                )}
                {e.formatted}
              </div>
            );
          })}
      </div>
    </div>
  );
}
