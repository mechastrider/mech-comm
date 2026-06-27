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
    <div className="status-bar">
      <span className="tag">VER {VERSION}</span>
      <span className="tag">{caption(status.label)}</span>
      <span className="spacer" />
      <span>UP {uptime(started.current)}</span>
      <span>{audio.sample_rate ? `${audio.sample_rate} Hz` : "— Hz"}</span>
      <span>{audio.frame_ms ? `${audio.frame_ms} ms` : "— ms"}</span>
      <span>{`${Math.round(snap.metrics.avg_latency_ms)} ms`}</span>
    </div>
  );
}
