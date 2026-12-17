import { RelayStatus } from "./CommRelay";
import { useRef } from "react";

import { useI18n } from "../i18n";
import { statusIsError, type UiSnapshot } from "../types";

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
  const { t } = useI18n();
  const started = useRef(Date.now());
  const audio = snap.settings_draft?.audio ?? {};
  const fault = statusIsError(snap.status);

  return (
    <footer className="status-bar" aria-label={t.sb_aria}>
      <span className="tag">MC/{VERSION}</span>
      <span className="spacer" />
      <RelayStatus />
      <span className="status-readout"><b>{t.sb_up}</b> {uptime(started.current)}</span>
      <span className="status-readout"><b>{t.sb_rate}</b> {audio.sample_rate ? `${audio.sample_rate} Hz` : "—"}</span>
      <span className="status-readout"><b>{t.sb_frame}</b> {audio.frame_ms ? `${audio.frame_ms} ms` : "—"}</span>
      <span className="status-readout"><b>{t.sb_lat}</b> {`${Math.round(snap.metrics.avg_latency_ms)} ms`}</span>
      <span className={`system-condition ${fault ? "system-fault" : "system-nominal"}`}>
        <i aria-hidden="true" />
        {fault ? t.sb_fault : t.sb_nominal}
      </span>
    </footer>
  );
}
