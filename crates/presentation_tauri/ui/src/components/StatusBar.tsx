import { useRef } from "react";

import { pipelineView, type UiSnapshot } from "../types";

const VERSION = "0.1.0";

function uptime(sinceMs: number): string {
  const s = Math.max(0, Math.floor((Date.now() - sinceMs) / 1000));
  const hh = String(Math.floor(s / 3600)).padStart(2, "0");
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

/// Bottom status bar: build, session telemetry, and overall system state.
export function StatusBar({ snap }: { snap: UiSnapshot }) {
  const started = useRef(Date.now());
  const audio = snap.settings_draft?.audio ?? {};
  const status = pipelineView(snap.status);

  return (
    <footer className="status-bar" aria-label="Session status">
      <span className="tag">MC/{VERSION}</span>
      <span className="spacer" />
      <span className="status-readout"><b>UP</b> {uptime(started.current)}</span>
      <span className="status-readout"><b>RATE</b> {audio.sample_rate ? `${audio.sample_rate} Hz` : "—"}</span>
      <span className="status-readout"><b>FRAME</b> {audio.frame_ms ? `${audio.frame_ms} ms` : "—"}</span>
      <span className="status-readout"><b>LAT</b> {`${Math.round(snap.metrics.avg_latency_ms)} ms`}</span>
      <span className={`system-condition ${status.label === "ERROR" ? "system-fault" : "system-nominal"}`}>
        <i aria-hidden="true" />
        {status.label === "ERROR" ? "SYSTEM FAULT" : "ALL SYSTEMS NOMINAL"}
      </span>
    </footer>
  );
}
