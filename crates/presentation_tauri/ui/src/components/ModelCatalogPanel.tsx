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

function formatApproxMb(bytes: number): number {
  return Math.round(bytes / 1_000_000);
}

function ModelDownloadActions({
  option,
  snap,
  installed,
}: {
  option: ModelDownloadOption;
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
    <div className="wiz-model-download-actions">
      {status && <span className="wiz-model-download-status">{status}</span>}
      {activePhase ? (
        <button className="btn-physical" type="button" onClick={() => cancelModelDownload()}>
          {t.wiz_download_cancel}
        </button>
      ) : (
        <button
          className="btn-physical"
          type="button"
          disabled={anotherActive}
          onClick={() => startModelDownload(option.id)}
        >
          {installed ? t.wiz_redownload : t.wiz_download}
        </button>
      )}
    </div>
  );
}

function ModelRadioRow({
  option,
  name,
  checked,
  onSelect,
  snap,
  installed,
}: {
  option: ModelDownloadOption;
  name: string;
  checked: boolean;
  onSelect?: () => void;
  snap: UiSnapshot;
  installed: boolean;
}) {
  const { t } = useI18n();

  return (
    <div className={`wiz-stt-option${checked ? " wiz-stt-option--selected" : ""}`}>
      <label className="wiz-stt-option-main">
        <input
          type="radio"
          name={name}
          checked={checked}
          onChange={() => onSelect?.()}
        />
        <span className="wiz-stt-option-text">
          <span className="wiz-stt-option-title">
            {option.display_name}
            {option.recommended ? (
              <span className="wiz-stt-badge">{t.wiz_recommended}</span>
            ) : null}
          </span>
          <span className="wiz-stt-option-meta">
            {t.wiz_model_size_mb(formatApproxMb(option.approx_bytes))}
          </span>
        </span>
      </label>
      <ModelDownloadActions option={option} snap={snap} installed={installed} />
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

  const activeSttId = selectedSttId ?? sttOptions[0]?.id ?? "";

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
        <div className="wiz-model-block">
          <div className="wiz-model-block-heading">{t.wiz_stt_block_heading}</div>
          <p className="modal-subtitle">{t.wiz_stt_block_hint}</p>
          <div className="wiz-stt-picker" role="radiogroup" aria-label={t.wiz_stt_block_heading}>
            {sttOptions.map((option) => (
              <ModelRadioRow
                key={option.id}
                option={option}
                name={`${listIdPrefix}-stt-model`}
                checked={activeSttId === option.id}
                onSelect={() => pickStt(option)}
                snap={snap}
                installed={isCatalogOptionInstalled(option, models)}
              />
            ))}
          </div>
        </div>
      )}

      {vadOption && (
        <div className="wiz-model-block">
          <div className="wiz-model-block-heading">{t.wiz_vad_block_heading}</div>
          <p className="modal-subtitle">{t.wiz_vad_block_hint}</p>
          <div className="wiz-stt-picker" role="radiogroup" aria-label={t.wiz_vad_block_heading}>
            <ModelRadioRow
              option={vadOption}
              name={`${listIdPrefix}-vad-model`}
              checked
              snap={snap}
              installed={isCatalogOptionInstalled(vadOption, models)}
            />
          </div>
        </div>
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
