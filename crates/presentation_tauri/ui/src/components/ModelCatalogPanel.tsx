import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from "react";

import {
  cancelModelDownload,
  startModelDownload,
  type ModelDownloadOption,
} from "../api";
import { setIn, setSherpaModelDir } from "../draft";
import { useI18n, type Dict, type LangCode } from "../i18n";
import { applySherpaModelOption } from "../sherpaSetup";
import { useModelSuggestions } from "../store";
import type { AppConfig, ModelReadinessStatus, ModelSuggestions, UiSnapshot } from "../types";
import { ModelPathRow } from "./Modal";

function modelStatusLabel(status: ModelReadinessStatus, t: Dict): string {
  switch (status) {
    case "Checking":
      return t.wiz_model_checking;
    case "Ready":
      return t.wiz_model_ready;
    case "NotInstalled":
      return t.wiz_model_not_installed;
    case "Broken":
      return t.wiz_model_broken;
    case "Unknown":
      return t.wiz_model_unknown;
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

function modelStatusBadgeClass(status: ModelReadinessStatus): string {
  switch (status) {
    case "Ready":
      return "status-badge status-badge--ready";
    case "NotInstalled":
    case "Checking":
      return "status-badge status-badge--pending";
    case "Broken":
      return "status-badge status-badge--fault";
    case "Unknown":
      return "status-badge status-badge--unknown";
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

function DownloadRow({
  option,
  label,
  snap,
  installed,
}: {
  option: ModelDownloadOption;
  label?: string;
  snap: UiSnapshot;
  installed: boolean;
}) {
  const { t } = useI18n();
  const dl = snap.model_download;
  const mine = dl?.spec_id === option.id ? dl : null;
  const activePhase =
    mine && ["connecting", "downloading", "extracting"].includes(mine.phase);
  const anotherActive =
    dl != null &&
    dl.spec_id !== option.id &&
    ["connecting", "downloading", "extracting"].includes(dl.phase);

  let status: string | null = null;
  if (mine) {
    if (mine.phase === "downloading" || mine.phase === "connecting") {
      const pct =
        mine.total && mine.total > 0
          ? `${Math.min(100, Math.round((mine.received / mine.total) * 100))}%`
          : `${Math.round(mine.received / 1_000_000)} MB`;
      status = t.wiz_download_progress(pct);
    } else if (mine.phase === "extracting") status = t.wiz_download_extracting;
    else if (mine.phase === "done") status = t.wiz_download_done;
    else if (mine.phase === "failed")
      status = `${t.wiz_download_failed}${mine.error ? `: ${mine.error}` : ""}`;
  } else if (installed) {
    status = t.wiz_download_done;
  }

  return (
    <div
      className={`adv-row adv-row-download${label ? "" : " adv-row-download--compact"}`}
    >
      {label ? <label className="adv-row-download-label">{label}</label> : null}
      {activePhase ? (
        <>
          <span className="val">{status}</span>
          <button className="btn-physical" type="button" onClick={() => cancelModelDownload()}>
            {t.wiz_download_cancel}
          </button>
        </>
      ) : (
        <>
          {status && <span className="val">{status}</span>}
          <button
            className="btn-physical"
            type="button"
            disabled={anotherActive}
            onClick={() => startModelDownload(option.id)}
          >
            {installed ? t.wiz_redownload : t.wiz_download}
          </button>
        </>
      )}
    </div>
  );
}

function normalizeModelPath(path: string): string {
  return path.replace(/\\/g, "/").replace(/\/+$/, "");
}

function isCatalogOptionInstalled(
  option: ModelDownloadOption,
  suggestions: ModelSuggestions,
): boolean {
  const install = normalizeModelPath(option.install_path);
  const target = option.target_name;
  const paths = option.engine == null ? suggestions.vad_onnx : suggestions.sherpa_folders;
  return paths.some((path) => {
    const normalized = normalizeModelPath(path);
    return (
      normalized === install ||
      normalized.endsWith(`/${target}`) ||
      normalized === target
    );
  });
}

/// Shared STT/VAD catalog picker, downloads, readiness badges, and optional
/// manual path fields — used by first-run wizard and Advanced Settings.
export function ModelCatalogPanel({
  snap,
  draft,
  lang,
  downloads,
  setDraft,
  listIdPrefix,
  showHeading = true,
}: {
  snap: UiSnapshot;
  draft: AppConfig;
  lang: LangCode;
  downloads: ModelDownloadOption[];
  setDraft: Dispatch<SetStateAction<AppConfig>>;
  listIdPrefix: string;
  showHeading?: boolean;
}) {
  const { t } = useI18n();
  const { models, refresh: refreshSuggestions } = useModelSuggestions();
  const [manualOpen, setManualOpen] = useState(false);
  const vad = draft.vad ?? {};
  const sherpa = draft.stt?.sherpa ?? {};

  const sttOptions = useMemo(
    () =>
      downloads
        .filter((d) => d.engine === "sherpa" && d.language === lang)
        .slice()
        .sort((a, b) => Number(b.recommended) - Number(a.recommended)),
    [downloads, lang],
  );
  const vadOption = useMemo(
    () => downloads.find((d) => d.engine === null) ?? null,
    [downloads],
  );

  const selectedSttId = useMemo(() => {
    const current = normalizeModelPath(sherpa.model_dir ?? "");
    if (!current) return null;
    const byPath = sttOptions.find((o) => {
      const install = normalizeModelPath(o.install_path);
      return current === install || current.endsWith(`/${o.target_name}`);
    });
    if (byPath) return byPath.id;
    const mode = sherpa.mode;
    if (mode) {
      const byMode = sttOptions.find((o) => o.sherpa_mode === mode);
      if (byMode) return byMode.id;
    }
    return null;
  }, [sherpa.model_dir, sherpa.mode, sttOptions]);

  const sttSelectValue = selectedSttId ?? sttOptions[0]?.id ?? "";

  const pickStt = (option: ModelDownloadOption) => {
    setDraft((d) => applySherpaModelOption(d, option));
  };

  const dl = snap.model_download;
  useEffect(() => {
    if (!dl || dl.phase !== "done" || !dl.installed_path) return;
    const path = dl.installed_path;
    const sttHit = sttOptions.find((o) => o.id === dl.spec_id);
    if (sttHit) {
      setDraft((d) =>
        applySherpaModelOption(d, {
          install_path: path,
          sherpa_mode: sttHit.sherpa_mode,
        }),
      );
    } else if (vadOption && dl.spec_id === vadOption.id) {
      setDraft((d) => setIn(d, ["vad", "model_path"], path));
    }
    refreshSuggestions();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dl?.phase, dl?.spec_id, dl?.installed_path]);

  return (
    <div className="adv-section">
      {showHeading && (
        <>
          <div className="modal-section-heading">{t.wiz_paths_heading}</div>
          <p className="modal-subtitle">{t.wiz_model_hint}</p>
        </>
      )}

      {sttOptions.length > 0 && (
        <>
          <div className="adv-row">
            <label>{t.wiz_stt_pick}</label>
            <select
              className="selector"
              value={sttSelectValue}
              onChange={(event) => {
                const option = sttOptions.find((o) => o.id === event.target.value);
                if (option) pickStt(option);
              }}
            >
              {sttOptions.map((option) => (
                <option key={option.id} value={option.id}>
                  {option.display_name}
                  {option.recommended ? ` (${t.wiz_recommended})` : ""}
                </option>
              ))}
            </select>
          </div>
          <div className="wiz-stt-downloads">
            {sttOptions.map((option) => (
              <DownloadRow
                key={option.id}
                option={option}
                label={t.wiz_download_stt(
                  option.target_name,
                  Math.round(option.approx_bytes / 1_000_000),
                )}
                snap={snap}
                installed={isCatalogOptionInstalled(option, models)}
              />
            ))}
          </div>
        </>
      )}

      {vadOption && (
        <DownloadRow
          option={vadOption}
          label={t.wiz_download_vad(vadOption.target_name)}
          snap={snap}
          installed={isCatalogOptionInstalled(vadOption, models)}
        />
      )}

      <div className="wiz-model-status-row">
        <span className="wiz-model-status-label">{t.wiz_model_status}</span>
        <span className={modelStatusBadgeClass(snap.stt_model_status)}>
          {modelStatusLabel(snap.stt_model_status, t)}
        </span>
      </div>
      <div className="wiz-model-status-row">
        <span className="wiz-model-status-label">{t.wiz_vad_status}</span>
        <span className={modelStatusBadgeClass(snap.vad_model_status)}>
          {modelStatusLabel(snap.vad_model_status, t)}
        </span>
      </div>

      <button
        className="btn-physical wiz-manual-toggle"
        type="button"
        aria-expanded={manualOpen}
        onClick={() => setManualOpen((open) => !open)}
      >
        {t.wiz_manual_paths}
      </button>
      {manualOpen && (
        <div className="wiz-manual-paths">
          <ModelPathRow
            label={t.side_sherpa_dir}
            listId={`${listIdPrefix}-sherpa`}
            value={sherpa.model_dir ?? ""}
            suggestions={models.sherpa_folders}
            onChange={(v) => setDraft((d) => setSherpaModelDir(d, v))}
          />
          <ModelPathRow
            label={t.adv_silero}
            listId={`${listIdPrefix}-vad`}
            value={vad.model_path ?? ""}
            suggestions={models.vad_onnx}
            onChange={(v) =>
              setDraft((d) => setIn(d, ["vad", "model_path"], v.trim() === "" ? null : v))
            }
          />
        </div>
      )}
    </div>
  );
}
