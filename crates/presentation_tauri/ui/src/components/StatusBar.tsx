import { useRef } from "react";

import { pipelineView, type UiSnapshot } from "../types";

const VERSION = "0.1.0";

function caption(label: string): string {
  if (label === "RUNNING") return "ACTIVE";
  if (label === "ERROR") return "FAULT";
  return "IDLE";
}

function uptime(sinceMs: number): string {
  const s = Math.max(0, Math.floor((Date.now() - sinceMs) / 1000));
  const hh = String(Math.floor(s / 3600)).padStart(2, "0");
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

/// Bottom status bar: version, pipeline caption, uptime, sample rate, frame,
/// latency. Mirrors egui `bottom_status_bar`.
export function StatusBar({ snap }: { snap: UiSnapshot }) {
  const started = useRef(Date.now());
  const audio = snap.settings_draft?.audio ?? {};
  const status = pipelineView(snap.status);

  return (
    <footer className="status-bar" aria-label="Session status">
      <span className="tag">MC/{VERSION}</span>
      <span className={`tag status-tag status-${caption(status.label).toLowerCase()}`}>
        <i aria-hidden="true" />{caption(status.label)}
      </span>
      <span className="spacer" />
      <span className="status-readout"><b>UP</b> {uptime(started.current)}</span>
      <span className="status-readout"><b>RATE</b> {audio.sample_rate ? `${audio.sample_rate} Hz` : "—"}</span>
      <span className="status-readout"><b>FRAME</b> {audio.frame_ms ? `${audio.frame_ms} ms` : "—"}</span>
      <span className="status-readout"><b>LAT</b> {`${Math.round(snap.metrics.avg_latency_ms)} ms`}</span>
    </footer>
  );
}
