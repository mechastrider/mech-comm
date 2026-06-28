import {
  changeDevice,
  changeProfile,
  openAdvancedSettings,
  persistSidePanelState,
  reloadSelectedProfile,
} from "../api";
import {
  keyboardModeLabel,
  saveStateLabel,
  type SidePanelSections,
  type SidePanelState,
  type UiSnapshot,
} from "../types";
import { Gauge } from "./Gauge";
import { Row, Section } from "./Section";

const DEFAULT_SECTIONS: SidePanelSections = {
  audio: true,
  profiles: true,
  vad: true,
  stt: true,
  keyboard: true,
};

/// Right side panel: collapsible strip + Settings (device, profiles, read-only
/// VAD/STT/Keyboard) and Metrics gauges. Mirrors egui `show_side_panel`.
export function SidePanel({ snap }: { snap: UiSnapshot }) {
  const cfg = snap.settings_draft ?? {};
  const sp: SidePanelState = cfg.ui?.side_panel ?? {
    collapsed: false,
    sections: DEFAULT_SECTIONS,
  };
  const sections = sp.sections ?? DEFAULT_SECTIONS;
  const collapsed = sp.collapsed;

  const persist = (next: Partial<SidePanelState>) =>
    persistSidePanelState({ collapsed, sections, ...next });

  const toggleSection = (key: keyof SidePanelSections) =>
    persist({ sections: { ...sections, [key]: !sections[key] } });

  const vad = cfg.vad ?? {};
  const stt = cfg.stt ?? {};
  const sherpa = stt.sherpa ?? {};
  const kb = cfg.keyboard ?? {};
  const m = snap.metrics;
  const saveLabel = saveStateLabel(snap.config_save_state);

  return (
    <aside className={`side-panel-shell${collapsed ? " collapsed" : ""}`} aria-label="Configuration and metrics">
      <button
        aria-expanded={!collapsed}
        aria-controls="settings-panel"
        className="collapse-strip"
        type="button"
        onClick={() => persist({ collapsed: !collapsed })}
        title={collapsed ? "Expand settings" : "Collapse settings"}
      >
        <span className="collapse-chevron" aria-hidden="true" />
        {collapsed && <span className="collapse-vert">SETTINGS</span>}
      </button>
      <div className="side-panel-separator" />
      <div className="side-panel" id="settings-panel" aria-hidden={collapsed}>
        <div className="panel-title-block">
          <span className="eyebrow">SYSTEM CONFIG</span>
          <h2 className="panel-heading">Settings</h2>
        </div>
        {saveLabel && <div className="save-status" role="status">{saveLabel}</div>}
        {snap.apply_running && (
          <div className="apply-status" role="status">Applying engine settings…</div>
        )}

        <button
          className="btn-physical advanced-btn"
          type="button"
          onClick={() => openAdvancedSettings()}
        >
          ADVANCED…
        </button>

        <Section
          title="Audio"
          open={sections.audio}
          onToggle={() => toggleSection("audio")}
        >
          <div className="row-label">Device</div>
          <select
            className="selector"
            value={snap.selected_device_id ?? ""}
            onChange={(e) => changeDevice(e.target.value)}
          >
            {snap.devices.length === 0 && <option value="">(no devices)</option>}
            {snap.devices.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
                {d.is_default ? " (default)" : ""}
              </option>
            ))}
          </select>
        </Section>

        <Section
          title="Profiles"
          open={sections.profiles}
          onToggle={() => toggleSection("profiles")}
        >
          <select
            className="selector"
            value={snap.selected_profile ?? ""}
            onChange={(e) => changeProfile(e.target.value)}
          >
            {!snap.selected_profile && <option value="">(none)</option>}
            {snap.profiles.map((p) => (
              <option key={p} value={p}>
                {p}
              </option>
            ))}
          </select>
          <button
            className="btn-physical btn-amber reload-btn"
            disabled={!snap.selected_profile}
            type="button"
            onClick={() => reloadSelectedProfile()}
          >
            RELOAD PROFILE
          </button>
        </Section>

        <Section
          title="VAD"
          open={sections.vad}
          onToggle={() => toggleSection("vad")}
        >
          <Row label="Threshold" value={Number(vad.threshold ?? 0).toFixed(2)} />
          <Row label="Pre-buffer" value={`${vad.pre_buffer_ms ?? 0} ms`} />
          <Row label="Min speech" value={`${vad.min_speech_ms ?? 0} ms`} />
          <Row label="Min silence" value={`${vad.min_silence_ms ?? 0} ms`} />
        </Section>

        <Section
          title="STT"
          open={sections.stt}
          onToggle={() => toggleSection("stt")}
        >
          <Row label="Engine" value={stt.engine ?? "vosk"} />
          {stt.engine === "sherpa" ? (
            <>
              <Row label="Mode" value={sherpa.mode ?? ""} />
              <Row label="Hotwords mode" value={sherpa.hotwords_mode ?? ""} />
              <Row label="Language" value={sherpa.language ?? ""} />
              <Row
                label="Sherpa dir"
                value={sherpa.model_dir || "(not set)"}
                warn={!sherpa.model_dir}
              />
              <Row
                label="Hotwords score"
                value={Number(sherpa.hotwords_score ?? 0).toFixed(2)}
              />
            </>
          ) : (
            <>
              <Row label="Language" value={stt.language ?? ""} />
              <Row
                label="Vosk folder"
                value={stt.model_path || "(not set)"}
                warn={!stt.model_path}
              />
            </>
          )}
        </Section>

        <Section
          title="Keyboard"
          open={sections.keyboard}
          onToggle={() => toggleSection("keyboard")}
        >
          <Row label="Mode" value={keyboardModeLabel(kb.mode ?? "")} />
          <Row label="Delay" value={`${kb.default_delay_ms ?? 0} ms`} />
        </Section>

        <h3 className="panel-heading metrics-heading">Metrics</h3>
        <Gauge
          label="Avg latency"
          fraction={m.avg_latency_ms / 1000}
          value={`${Math.round(m.avg_latency_ms)} ms`}
        />
        <Gauge
          label="Commands"
          fraction={m.command_count / 25}
          value={String(m.command_count)}
        />
        <Gauge
          label="Errors"
          fraction={m.error_count / 10}
          value={String(m.error_count)}
          color="var(--red-alert)"
        />
        <Gauge
          label="Dropped"
          fraction={m.dropped_chunks / 10}
          value={String(m.dropped_chunks)}
        />
      </div>
    </aside>
  );
}
