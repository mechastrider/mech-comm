import { useRef, useState } from "react";

import {
  changeDevice,
  changeLanguage,
  changeProfile,
  openAdvancedSettings,
  persistSidePanelState,
  reloadSelectedProfile,
} from "../api";
import { LANGUAGES, useI18n } from "../i18n";
import { modeSupportsHotwords } from "../sherpaSetup";
import {
  keyboardModeLabel,
  profileIsLoading,
  type SidePanelSections,
  type SidePanelState,
  type UiSnapshot,
} from "../types";
import { ProfileLoadCard } from "./ProfileLoadCard";
import { Gauge } from "./Gauge";
import { AboutModal } from "./AboutModal";
import { CommandReferenceModal } from "./CommandReferenceModal";
import { ObsDockModal } from "./ObsDockModal";
import { Row, Section } from "./Section";
import { WebViewSafeSelect } from "./WebViewSafeSelect";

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
  const { t, lang } = useI18n();
  const profileBusy = profileIsLoading(snap) || snap.apply_running;
  const [obsOpen, setObsOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [commandReferenceOpen, setCommandReferenceOpen] = useState(false);
  const commandReferenceButtonRef = useRef<HTMLButtonElement>(null);
  const aboutButtonRef = useRef<HTMLButtonElement>(null);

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

  return (
    <>
      <aside
        className={`side-panel-shell${collapsed ? " collapsed" : ""}`}
        aria-label={t.side_aria}
      >
        <button
          aria-expanded={!collapsed}
          aria-controls="settings-panel"
          className="collapse-strip"
          type="button"
          onClick={() => persist({ collapsed: !collapsed })}
          title={collapsed ? t.side_expand : t.side_collapse}
        >
          <span className="collapse-chevron" aria-hidden="true" />
          {collapsed && <span className="collapse-vert">{t.side_settings}</span>}
        </button>
        <div className="side-panel-separator" />
        <div className="side-panel" id="settings-panel" aria-hidden={collapsed}>
          <div className="panel-title-block">
            <span className="eyebrow">{t.side_eyebrow}</span>
            <h2 className="panel-heading">{t.side_heading}</h2>
          </div>
          {snap.apply_running && (
            <div className="apply-status" role="status">
              {t.side_applying}
            </div>
          )}

        <div className="filter-group" role="group" aria-label={t.side_lang_aria}>
          {LANGUAGES.map((l) => (
            <button
              aria-pressed={lang === l.code}
              className={`filter-toggle ${lang === l.code ? "active" : ""}`}
              disabled={snap.apply_running || profileBusy}
              key={l.code}
              type="button"
              onClick={() => {
                if (lang !== l.code) changeLanguage(l.code);
              }}
            >
              {l.label}
            </button>
          ))}
        </div>

        <div className="sidebar-actions">
          <button
            className="btn-physical sidebar-action advanced-btn"
            data-tour="advanced-settings"
            type="button"
            onClick={() => openAdvancedSettings()}
          >
            <span>{t.side_advanced}</span>
            <small>{t.side_advanced_sub}</small>
          </button>
          <button
            className="btn-physical sidebar-action obs-setup-btn"
            type="button"
            onClick={() => setObsOpen(true)}
          >
            <span>{t.side_obs}</span>
            <small>{t.side_obs_sub}</small>
          </button>
          <button
            className="btn-physical sidebar-action about-btn"
            ref={aboutButtonRef}
            type="button"
            onClick={() => setAboutOpen(true)}
          >
            <span>{t.side_about}</span>
            <small>{t.side_about_sub}</small>
          </button>
        </div>

        <Section
          id="audio"
          title={t.side_audio}
          open={sections.audio}
          onToggle={() => toggleSection("audio")}
        >
          <div className="row-label">{t.side_device}</div>
          <WebViewSafeSelect
            className="selector"
            value={snap.selected_device_id ?? ""}
            onValueChange={changeDevice}
          >
            {snap.devices.length === 0 && (
              <option value="">{t.side_no_devices}</option>
            )}
            {snap.devices.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
                {d.is_default ? t.side_default_suffix : ""}
              </option>
            ))}
          </WebViewSafeSelect>
        </Section>

        <Section
          id="command-profile"
          title={t.side_profile}
          open={sections.profiles}
          onToggle={() => toggleSection("profiles")}
          dataTour="command-profile"
        >
          <div className="row-label">{t.side_active_profile}</div>
          <WebViewSafeSelect
            className="selector"
            aria-label={t.side_active_profile}
            value={snap.selected_profile ?? ""}
            onValueChange={changeProfile}
            disabled={profileBusy}
          >
            {!snap.selected_profile && <option value="">{t.side_none}</option>}
            {snap.profiles.map((p) => (
              <option key={p} value={p}>
                {p}
              </option>
            ))}
          </WebViewSafeSelect>
          <ProfileLoadCard snap={snap} />
          <button
            className="btn-physical btn-amber reload-btn"
            disabled={!snap.selected_profile || profileBusy}
            type="button"
            onClick={() => reloadSelectedProfile()}
          >
            {t.side_reload}
          </button>
          <button
            className="btn-physical command-reference-btn"
            disabled={!snap.selected_profile || profileBusy}
            ref={commandReferenceButtonRef}
            type="button"
            onClick={() => setCommandReferenceOpen(true)}
          >
            <span>{t.side_reference}</span>
            <small>{t.side_reference_sub}</small>
          </button>
        </Section>

        <Section
          id="vad"
          title={t.side_vad}
          open={sections.vad}
          onToggle={() => toggleSection("vad")}
        >
          <Row label={t.side_threshold} value={Number(vad.threshold ?? 0).toFixed(2)} />
          <Row label={t.side_pre_buffer} value={`${vad.pre_buffer_ms ?? 0} ms`} />
          <Row label={t.side_min_speech} value={`${vad.min_speech_ms ?? 0} ms`} />
          <Row label={t.side_min_silence} value={`${vad.min_silence_ms ?? 0} ms`} />
        </Section>

        <Section
          id="stt"
          title={t.side_stt}
          open={sections.stt}
          onToggle={() => toggleSection("stt")}
        >
          <Row label={t.side_engine} value="sherpa" />
          <Row label={t.side_mode} value={sherpa.mode ?? ""} />
          {modeSupportsHotwords(sherpa.mode) && (
            <Row label={t.side_hotwords_mode} value={sherpa.hotwords_mode ?? ""} />
          )}
          <Row label={t.side_language} value={sherpa.language ?? ""} />
          <Row
            label={t.side_sherpa_dir}
            value={sherpa.model_dir || t.side_not_set}
            warn={!sherpa.model_dir}
          />
          {modeSupportsHotwords(sherpa.mode) && (
            <Row
              label={t.side_hotwords_score}
              value={Number(sherpa.hotwords_score ?? 0).toFixed(2)}
            />
          )}
        </Section>

        <Section
          id="keyboard"
          title={t.side_keyboard}
          open={sections.keyboard}
          onToggle={() => toggleSection("keyboard")}
        >
          <Row label={t.side_mode} value={keyboardModeLabel(kb.mode ?? "")} />
          <Row label={t.side_delay} value={`${kb.default_delay_ms ?? 0} ms`} />
        </Section>

        <h3 className="panel-heading metrics-heading">{t.side_metrics}</h3>
        <Gauge
          label={t.side_g_latency}
          fraction={m.avg_latency_ms / 1000}
          value={`${Math.round(m.avg_latency_ms)} ms`}
        />
        <Gauge
          label={t.side_g_commands}
          fraction={m.command_count / 25}
          value={String(m.command_count)}
        />
        <Gauge
          label={t.side_g_errors}
          fraction={m.error_count / 10}
          value={String(m.error_count)}
          color="var(--red-alert)"
        />
        <Gauge
          label={t.side_g_dropped}
          fraction={m.dropped_chunks / 10}
          value={String(m.dropped_chunks)}
        />
        </div>
      </aside>
      {obsOpen && <ObsDockModal snap={snap} onClose={() => setObsOpen(false)} />}
      {aboutOpen && (
        <AboutModal
          onClose={() => {
            setAboutOpen(false);
            queueMicrotask(() => aboutButtonRef.current?.focus());
          }}
        />
      )}
      {commandReferenceOpen && (
        <CommandReferenceModal
          onClose={() => {
            setCommandReferenceOpen(false);
            queueMicrotask(() => commandReferenceButtonRef.current?.focus());
          }}
        />
      )}
    </>
  );
}
