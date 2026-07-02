import { useEffect, useMemo, useState } from "react";

import {
  getObsOverlayStatus,
  persistObsOverlayConfig,
  type ObsOverlayConfig,
  type ObsOverlayStatus,
} from "../api";
import { setIn, numOr, clampInt } from "../draft";
import { useI18n, type Dict } from "../i18n";
import type { UiSnapshot } from "../types";
import { Modal } from "./Modal";

type ObsTab = "setup" | "appearance";

const PREVIEW_SIZES: {
  id: string;
  orient: "v" | "h" | null;
  w: number;
  h: number;
}[] = [
  { id: "v280", orient: "v", w: 280, h: 720 },
  { id: "v320", orient: "v", w: 320, h: 900 },
  { id: "h640", orient: "h", w: 640, h: 280 },
  { id: "custom", orient: null, w: 320, h: 720 },
];

function previewSizeLabel(
  size: (typeof PREVIEW_SIZES)[number],
  t: Dict,
): string {
  if (size.orient === "v") return t.obs_size_vertical(size.w, size.h);
  if (size.orient === "h") return t.obs_size_horizontal(size.w, size.h);
  return t.obs_size_custom;
}

function defaultObsConfig(): ObsOverlayConfig {
  return {
    enabled: false,
    listen_port: 17878,
    layout: "auto",
    density: "normal",
    log_mode: "mirror_app",
    max_events: 50,
    font_size_px: 12,
  };
}

function normalizeObsConfig(raw: unknown): ObsOverlayConfig {
  const base = defaultObsConfig();
  if (!raw || typeof raw !== "object") return base;
  const o = raw as Record<string, unknown>;
  return {
    enabled: Boolean(o.enabled),
    listen_port:
      typeof o.listen_port === "number" ? o.listen_port : base.listen_port,
    layout: typeof o.layout === "string" ? o.layout : base.layout,
    density: typeof o.density === "string" ? o.density : base.density,
    log_mode: typeof o.log_mode === "string" ? o.log_mode : base.log_mode,
    max_events:
      typeof o.max_events === "number" ? o.max_events : base.max_events,
    font_size_px:
      typeof o.font_size_px === "number" ? o.font_size_px : base.font_size_px,
  };
}

function buildPreviewUrl(
  baseUrl: string,
  draft: ObsOverlayConfig,
  width: number,
  height: number,
  sample: boolean,
): string {
  const url = new URL(baseUrl);
  url.searchParams.set("preview", sample ? "sample" : "live");
  if (draft.layout && draft.layout !== "auto") {
    url.searchParams.set("layout", draft.layout);
  }
  if (draft.density === "compact") {
    url.searchParams.set("density", "compact");
  }
  url.searchParams.set("font_size_px", String(draft.font_size_px));
  url.searchParams.set("_w", String(width));
  url.searchParams.set("_h", String(height));
  return url.toString();
}

function statusLabel(status: ObsOverlayStatus | null, t: Dict): string {
  if (!status) return t.obs_status_unknown;
  if (!status.enabled) return t.obs_status_disabled;
  if (status.state === "running") return t.obs_status_running;
  if (status.state === "failed") return t.obs_status_failed;
  return t.obs_status_stopped;
}

/// OBS operator dock setup and appearance editor with live preview iframe.
export function ObsDockModal({
  snap,
  onClose,
}: {
  snap: UiSnapshot;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const seed = normalizeObsConfig(snap.settings_draft?.obs_overlay);
  const [tab, setTab] = useState<ObsTab>("setup");
  const [draft, setDraft] = useState<ObsOverlayConfig>(seed);
  const [status, setStatus] = useState<ObsOverlayStatus | null>(null);
  const [previewSize, setPreviewSize] = useState(PREVIEW_SIZES[0].id);
  const [previewW, setPreviewW] = useState(PREVIEW_SIZES[0].w);
  const [previewH, setPreviewH] = useState(PREVIEW_SIZES[0].h);
  const [samplePreview, setSamplePreview] = useState(true);
  const [copyNote, setCopyNote] = useState("");
  const [saving, setSaving] = useState(false);

  const set = (path: string[], value: unknown) =>
    setDraft((d) => setIn(d, path, value) as ObsOverlayConfig);

  const refreshStatus = () => {
    getObsOverlayStatus()
      .then(setStatus)
      .catch((e) => console.error("get_obs_overlay_status failed", e));
  };

  useEffect(() => {
    refreshStatus();
  }, []);

  useEffect(() => {
    if (tab === "appearance") {
      refreshStatus();
    }
  }, [tab]);

  const dockUrl = status?.url ?? `http://127.0.0.1:${draft.listen_port}/dock`;
  const overlayUrl =
    status?.overlay_url ?? `http://127.0.0.1:${draft.listen_port}/overlay`;
  const previewLive = status?.state === "running";

  const previewSrc = useMemo(
    () => buildPreviewUrl(dockUrl, draft, previewW, previewH, samplePreview),
    [dockUrl, draft, previewW, previewH, samplePreview],
  );

  const dirty = JSON.stringify(draft) !== JSON.stringify(seed);

  const onPreviewSizeChange = (id: string) => {
    setPreviewSize(id);
    const size = PREVIEW_SIZES.find((candidate) => candidate.id === id);
    if (size && size.id !== "custom") {
      setPreviewW(size.w);
      setPreviewH(size.h);
    }
  };

  const copyUrl = async () => {
    try {
      await navigator.clipboard.writeText(dockUrl);
      setCopyNote(t.obs_copied_dock);
    } catch (e) {
      console.error("copy failed", e);
      setCopyNote(t.obs_copy_failed);
    }
  };

  const copyOverlayUrl = async () => {
    try {
      await navigator.clipboard.writeText(overlayUrl);
      setCopyNote(t.obs_copied_overlay);
    } catch (e) {
      console.error("copy failed", e);
      setCopyNote(t.obs_copy_failed);
    }
  };

  const save = async () => {
    setSaving(true);
    // Enforce valid ranges before persisting; per-keystroke editing stays free.
    const sanitized: ObsOverlayConfig = {
      ...draft,
      listen_port: clampInt(draft.listen_port, 1024, 65535, defaultObsConfig().listen_port),
      max_events: clampInt(draft.max_events, 5, 200, defaultObsConfig().max_events),
      font_size_px: clampInt(draft.font_size_px, 9, 18, defaultObsConfig().font_size_px),
    };
    setDraft(sanitized);
    try {
      await persistObsOverlayConfig(sanitized);
      refreshStatus();
      setCopyNote(t.obs_saved);
    } catch (e) {
      console.error("persist_obs_overlay_config failed", e);
      setCopyNote(t.obs_save_failed);
    } finally {
      setSaving(false);
    }
  };

  const footer = (
    <>
      <button
        className="btn-physical btn-start"
        disabled={!dirty || saving}
        onClick={() => void save()}
      >
        {t.obs_save}
      </button>
      <button className="btn-physical btn-stop" onClick={onClose}>
        {t.modal_close}
      </button>
      {copyNote && <span className="save-status">{copyNote}</span>}
    </>
  );

  return (
    <Modal
      title={t.obs_title}
      subtitle={t.obs_subtitle}
      onClose={onClose}
      footer={footer}
    >
      <div className="obs-dialog">
        <div className="obs-tabs" role="tablist" aria-label={t.obs_tabs_aria}>
          <button
            type="button"
            className={`obs-tab ${tab === "setup" ? "active" : ""}`}
            role="tab"
            aria-selected={tab === "setup"}
            onClick={() => setTab("setup")}
          >
            {t.obs_tab_setup}
          </button>
          <button
            type="button"
            className={`obs-tab ${tab === "appearance" ? "active" : ""}`}
            role="tab"
            aria-selected={tab === "appearance"}
            onClick={() => setTab("appearance")}
          >
            {t.obs_tab_appearance}
          </button>
        </div>

        {tab === "setup" && (
          <section className="obs-panel">
            <p className="panel-intro">{t.obs_intro}</p>
            <div className="adv-row">
              <label>
                <input
                  type="checkbox"
                  checked={draft.enabled}
                  onChange={(e) => set(["enabled"], e.target.checked)}
                />{" "}
                {t.obs_enable}
              </label>
            </div>
            <div className="adv-row">
              <label>{t.obs_port}</label>
              <input
                className="adv-text obs-port-input"
                type="number"
                min={1024}
                max={65535}
                value={draft.listen_port}
                onChange={(e) =>
                  set(["listen_port"], numOr(e.target.value, draft.listen_port))
                }
              />
            </div>
            <div className="adv-row">
              <label>{t.obs_dock_url}</label>
              <div className="obs-url-row">
                <input className="adv-text" type="text" readOnly value={dockUrl} />
                <button className="btn-physical" type="button" onClick={() => void copyUrl()}>
                  {t.obs_copy}
                </button>
              </div>
            </div>
            <div className="adv-row">
              <label>{t.obs_overlay_url}</label>
              <div className="obs-url-row">
                <input
                  className="adv-text"
                  type="text"
                  readOnly
                  value={overlayUrl}
                />
                <button
                  className="btn-physical"
                  type="button"
                  onClick={() => void copyOverlayUrl()}
                >
                  {t.obs_copy}
                </button>
              </div>
            </div>
            <p className="panel-intro">{t.obs_overlay_hint}</p>
            <div className="adv-row">
              <label>{t.obs_server_status}</label>
              <span className={`obs-status obs-status--${status?.state ?? "stopped"}`}>
                {statusLabel(status, t)}
                {status?.error ? ` — ${status.error}` : ""}
              </span>
            </div>
            <ol className="obs-steps">
              <li>{t.obs_step_dock}</li>
              <li>{t.obs_step_overlay}</li>
              <li>{t.obs_step_localhost}</li>
            </ol>
          </section>
        )}

        {tab === "appearance" && (
          <section className="obs-panel obs-panel--split">
            <div className="obs-appearance-form">
              <div className="adv-row">
                <label>{t.obs_layout}</label>
                <select
                  className="selector"
                  value={draft.layout}
                  onChange={(e) => set(["layout"], e.target.value)}
                >
                  <option value="auto">{t.obs_layout_auto}</option>
                  <option value="vertical">{t.obs_layout_vertical}</option>
                  <option value="horizontal">{t.obs_layout_horizontal}</option>
                </select>
              </div>
              <div className="adv-row">
                <label>{t.obs_density}</label>
                <select
                  className="selector"
                  value={draft.density}
                  onChange={(e) => set(["density"], e.target.value)}
                >
                  <option value="normal">{t.obs_density_normal}</option>
                  <option value="compact">{t.obs_density_compact}</option>
                </select>
              </div>
              <div className="adv-row">
                <label>{t.obs_log_mode}</label>
                <select
                  className="selector"
                  value={draft.log_mode}
                  onChange={(e) => set(["log_mode"], e.target.value)}
                >
                  <option value="mirror_app">{t.obs_log_mirror}</option>
                  <option value="stream">{t.obs_log_stream}</option>
                  <option value="debug">{t.obs_log_debug}</option>
                </select>
              </div>
              <div className="adv-row">
                <label>{t.obs_max_events}</label>
                <input
                  className="adv-text obs-port-input"
                  type="number"
                  min={5}
                  max={200}
                  value={draft.max_events}
                  onChange={(e) =>
                    set(["max_events"], numOr(e.target.value, draft.max_events))
                  }
                />
              </div>
              <div className="adv-row">
                <label>{t.obs_font_size}</label>
                <input
                  className="adv-text obs-port-input"
                  type="number"
                  min={9}
                  max={18}
                  value={draft.font_size_px}
                  onChange={(e) =>
                    set(["font_size_px"], numOr(e.target.value, draft.font_size_px))
                  }
                />
              </div>
            </div>
            <div className="obs-preview">
              <div className="obs-preview-controls">
                <label>
                  {t.obs_preview}
                  <select
                    className="selector"
                    value={previewSize}
                    onChange={(e) => onPreviewSizeChange(e.target.value)}
                  >
                    {PREVIEW_SIZES.map((p) => (
                      <option key={p.id} value={p.id}>
                        {previewSizeLabel(p, t)}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  <input
                    type="checkbox"
                    checked={samplePreview}
                    onChange={(e) => setSamplePreview(e.target.checked)}
                  />{" "}
                  {t.obs_sample}
                </label>
                {previewSize === "custom" && (
                  <>
                    <input
                      className="adv-text obs-preview-dim"
                      type="number"
                      min={180}
                      max={1200}
                      value={previewW}
                      onChange={(e) => setPreviewW(numOr(e.target.value, previewW))}
                    />
                    <span>×</span>
                    <input
                      className="adv-text obs-preview-dim"
                      type="number"
                      min={180}
                      max={1200}
                      value={previewH}
                      onChange={(e) => setPreviewH(numOr(e.target.value, previewH))}
                    />
                  </>
                )}
              </div>
              <div
                className="obs-preview-viewport"
                style={{ width: previewW, height: previewH }}
              >
                {previewLive ? (
                  <iframe title={t.obs_preview_title} src={previewSrc} />
                ) : (
                  <p className="obs-preview-placeholder">
                    {t.obs_preview_placeholder(dockUrl)}
                  </p>
                )}
              </div>
              <p className="obs-preview-note">{t.obs_preview_note}</p>
            </div>
          </section>
        )}
      </div>
    </Modal>
  );
}
