import { useEffect, useMemo, useRef, useState } from "react";

import {
  applyRiskySettings,
  cancelModelDownload,
  changeDevice,
  changeProfile,
  completeFirstRun,
  dismissFirstRun,
  listModelDownloads,
  listProfileSummaries,
  startListening,
  startModelDownload,
  stopListening,
  toggleVoiceInput,
  updateFirstRunDraft,
  type ModelDownloadOption,
  type ProfileSummary,
} from "../api";
import { setIn, setSherpaModelDir } from "../draft";
import { I18nProvider, normalizeLang, useI18n, type Dict, type LangCode, LANGUAGES } from "../i18n";
import { useModelSuggestions } from "../store";
import type { AppConfig, ModelReadinessStatus, UiSnapshot } from "../types";
import { PIPELINE_EVENT_TYPE, statusIsRunning } from "../types";
import { Modal, ModelPathRow } from "./Modal";

const SHERPA_SETUP: Record<LangCode, { mode: string; folder: string }> = {
  en: {
    mode: "streaming_transducer",
    folder: "sherpa-onnx-streaming-zipformer-en-2023-06-26",
  },
  ru: {
    mode: "offline_transducer",
    folder: "sherpa-onnx-small-zipformer-ru-2024-09-18",
  },
};

/** Catalogued Sherpa install folders — language switches may safely retarget these. */
const KNOWN_SHERPA_FOLDERS = [
  "sherpa-onnx-streaming-zipformer-en-2023-06-26",
  "sherpa-onnx-small-zipformer-ru-2024-09-18",
  "sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16",
  "sherpa-onnx-nemo-transducer-giga-am-v3-russian-2025-12-16",
] as const;

function suggestedModelDir(lang: LangCode): string {
  return `./models/${SHERPA_SETUP[lang].folder}`;
}

function isKnownSuggestedModelDir(path: string): boolean {
  const normalized = path.replace(/\\/g, "/").replace(/\/+$/, "");
  return KNOWN_SHERPA_FOLDERS.some(
    (folder) =>
      normalized === `./models/${folder}` || normalized.endsWith(`/${folder}`),
  );
}

function applySherpaModelOption(
  draft: AppConfig,
  option: Pick<ModelDownloadOption, "install_path" | "sherpa_mode">,
): AppConfig {
  let next = setIn(draft, ["stt", "engine"], "sherpa");
  next = setIn(next, ["stt", "sherpa", "model_dir"], option.install_path);
  if (option.sherpa_mode) {
    next = setIn(next, ["stt", "sherpa", "mode"], option.sherpa_mode);
    if (
      option.sherpa_mode === "offline_nemo_ctc" ||
      option.sherpa_mode === "offline_sense_voice"
    ) {
      next = setIn(next, ["stt", "sherpa", "decoding_method"], "greedy_search");
    }
  }
  return next;
}

function applySherpaLanguageSetup(draft: AppConfig, code: LangCode): AppConfig {
  const setup = SHERPA_SETUP[code];
  let next = setIn(draft, ["language"], code);
  next = setIn(next, ["stt", "language"], code);
  next = setIn(next, ["stt", "sherpa", "language"], code);
  next = setIn(next, ["stt", "engine"], "sherpa");
  next = setIn(next, ["stt", "sherpa", "mode"], setup.mode);
  const current = (next.stt?.sherpa?.model_dir ?? "").trim();
  // Only auto-switch when empty or still on a stock suggested folder —
  // never clobber a custom path just because it lives under ./models/.
  if (!current || isKnownSuggestedModelDir(current)) {
    next = setIn(next, ["stt", "sherpa", "model_dir"], suggestedModelDir(code));
  }
  return next;
}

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

const STEPS = ["language", "model", "profile", "microphone", "voice"] as const;
type Step = (typeof STEPS)[number];

const TEST_PHRASE: Record<LangCode, string> = {
  en: "squad attack target",
  ru: "отряд атакуй цель",
};

/// First-run wizard: language → models → game profile/apply → microphone →
/// live voice check. Rust owns apply completion and final validation; dismiss
/// closes the wizard for this session only.
export function FirstRunModal({ snap }: { snap: UiSnapshot }) {
  const seed = snap.first_run_draft ?? snap.settings_draft;
  const [draft, setDraft] = useState<AppConfig>(() =>
    applySherpaLanguageSetup(structuredClone(seed), normalizeLang(seed.language)),
  );
  const [lang, setLang] = useState<LangCode>(() => normalizeLang(seed.language));
  const [stepIdx, setStepIdx] = useState(0);
  const step: Step = STEPS[stepIdx];

  const set = (path: string[], value: unknown) =>
    setDraft((d) => setIn(d, path, value));

  const pickLanguage = (code: LangCode) => {
    setLang(code);
    setDraft((d) => applySherpaLanguageSetup(d, code));
  };

  return (
    <I18nProvider lang={lang}>
      <WizardBody
        snap={snap}
        draft={draft}
        lang={lang}
        stepIdx={stepIdx}
        setStepIdx={setStepIdx}
        step={step}
        set={set}
        setDraft={setDraft}
        pickLanguage={pickLanguage}
      />
    </I18nProvider>
  );
}

function WizardBody({
  snap,
  draft,
  lang,
  stepIdx,
  setStepIdx,
  step,
  set,
  setDraft,
  pickLanguage,
}: {
  snap: UiSnapshot;
  draft: AppConfig;
  lang: LangCode;
  stepIdx: number;
  setStepIdx: (updater: (i: number) => number) => void;
  step: Step;
  set: (path: string[], value: unknown) => void;
  setDraft: React.Dispatch<React.SetStateAction<AppConfig>>;
  pickLanguage: (code: LangCode) => void;
}) {
  const { t } = useI18n();
  const [profiles, setProfiles] = useState<ProfileSummary[]>([]);
  const [profileId, setProfileId] = useState<string | null>(
    snap.selected_profile,
  );
  const [downloads, setDownloads] = useState<ModelDownloadOption[]>([]);
  const watermark = useRef<number | null>(null);
  const mutedByWizard = useRef(false);
  const voiceStarted = useRef(false);
  const [pendingApplyGeneration, setPendingApplyGeneration] = useState<number | null>(null);

  useEffect(() => {
    listProfileSummaries()
      .then(setProfiles)
      .catch((e) => console.error("list_profile_summaries failed", e));
    listModelDownloads()
      .then(setDownloads)
      .catch((e) => console.error("list_model_downloads failed", e));
  }, []);

  useEffect(() => {
    updateFirstRunDraft(draft).catch((e) =>
      console.error("update_first_run_draft failed", e),
    );
  }, [draft]);

  useEffect(() => {
    if (step !== "profile" || pendingApplyGeneration === null) return;
    const apply = snap.settings_apply_status;
    if (apply.generation !== pendingApplyGeneration) return;
    if (apply.state === "Applied") {
      if (!profileId) return;
      let active = true;
      changeProfile(profileId)
        .then(() => {
          if (!active) return;
          setPendingApplyGeneration(null);
          setStepIdx((i) => Math.min(i + 1, STEPS.length - 1));
        })
        .catch((e) => {
          if (!active) return;
          setPendingApplyGeneration(null);
          console.error("change_profile after apply failed", e);
        });
      return () => {
        active = false;
      };
    } else if (typeof apply.state === "object" && "Failed" in apply.state) {
      setPendingApplyGeneration(null);
    }
  }, [
    pendingApplyGeneration,
    profileId,
    setStepIdx,
    snap.settings_apply_status.generation,
    snap.settings_apply_status.state,
    step,
  ]);

  useEffect(() => {
    if (step === "microphone") {
      startListening();
      return () => {
        stopListening();
      };
    }
    return undefined;
  }, [step]);

  useEffect(() => {
    if (step !== "voice") return undefined;
    if (
      snap.apply_running ||
      snap.settings_apply_status.state !== "Applied" ||
      snap.stt_model_status !== "Ready" ||
      snap.vad_model_status !== "Ready" ||
      voiceStarted.current
    ) {
      return undefined;
    }
    voiceStarted.current = true;
    if (snap.voice_input_enabled) {
      mutedByWizard.current = true;
      toggleVoiceInput();
    }
    watermark.current = null;
    startListening();
    return undefined;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    step,
    snap.apply_running,
    snap.settings_apply_status.state,
    snap.stt_model_status,
    snap.vad_model_status,
  ]);

  useEffect(() => {
    if (step === "voice" && watermark.current === null && statusIsRunning(snap.status)) {
      watermark.current = snap.events.length
        ? snap.events[snap.events.length - 1].id
        : 0;
    }
  }, [step, snap.status, snap.events]);

  const teardownVoice = () => {
    if (voiceStarted.current) {
      stopListening();
      if (mutedByWizard.current) toggleVoiceInput();
      voiceStarted.current = false;
      mutedByWizard.current = false;
    }
  };

  useEffect(() => teardownVoice, []);

  const finish = () => {
    completeFirstRun().catch((e) => console.error("complete_first_run failed", e));
  };

  const dismiss = () => {
    teardownVoice();
    dismissFirstRun();
  };

  const goNext = async () => {
    if (step === "profile") {
      if (!profileId) return;
      voiceStarted.current = false;
      const applyingDraft = setIn(draft, ["active_profile_id"], profileId);
      setDraft(applyingDraft);
      try {
        const generation = await applyRiskySettings(applyingDraft);
        setPendingApplyGeneration(generation);
      } catch (e) {
        console.error("apply_risky_settings failed", e);
      }
      return;
    }
    setStepIdx((i) => Math.min(i + 1, STEPS.length - 1));
  };

  const goBack = () => {
    if (step === "voice") teardownVoice();
    setStepIdx((i) => Math.max(i - 1, 0));
  };

  const isLast = stepIdx === STEPS.length - 1;
  const modelsReady =
    snap.stt_model_status === "Ready" && snap.vad_model_status === "Ready";
  const applyReady = snap.settings_apply_status.state === "Applied";
  const profileReady = profileId !== null && snap.selected_profile === profileId;
  const finishDisabled =
    isLast && (!modelsReady || !applyReady || !profileReady || snap.apply_running);
  const nextDisabled =
    step === "profile" &&
    (!modelsReady || !profileId || pendingApplyGeneration !== null || snap.apply_running);

  const footer = (
    <div className="wizard-footer-actions">
      {stepIdx > 0 && (
        <button className="btn-physical" type="button" onClick={goBack}>
          {t.wiz_back}
        </button>
      )}
      {isLast ? (
        <button
          className="btn-physical btn-start"
          type="button"
          disabled={finishDisabled}
          title={!modelsReady || !applyReady ? t.wiz_finish_disabled_reason : undefined}
          onClick={finish}
        >
          {t.wiz_finish}
        </button>
      ) : (
        <button
          className="btn-physical btn-start"
          type="button"
          disabled={nextDisabled}
          onClick={goNext}
        >
          {t.wiz_next}
        </button>
      )}
      <button className="btn-physical" type="button" onClick={dismiss}>
        {t.wiz_setup_later}
      </button>
      {((isLast && (!modelsReady || !applyReady)) ||
        (step === "profile" && !modelsReady)) && (
        <span className="wizard-footer-hint">{t.wiz_finish_disabled_reason}</span>
      )}
    </div>
  );

  return (
    <Modal
      title={t.wiz_title}
      subtitle={`${t.wiz_step_of(stepIdx + 1, STEPS.length)}`}
      onClose={dismiss}
      footer={footer}
      panelClassName="wizard-modal"
      closeOnOverlayClick={false}
      closeOnEscape={false}
      showCloseButton={false}
    >
      {step === "language" && (
        <LanguageStep lang={lang} pickLanguage={pickLanguage} />
      )}
      {step === "microphone" && <MicrophoneStep snap={snap} />}
      {step === "model" && (
        <ModelStep
          snap={snap}
          draft={draft}
          lang={lang}
          downloads={downloads}
          set={set}
          setDraft={setDraft}
        />
      )}
      {step === "profile" && (
        <ProfileStep
          profiles={profiles}
          profileId={profileId}
          setProfileId={setProfileId}
        />
      )}
      {step === "voice" && (
        <VoiceStep snap={snap} lang={lang} watermark={watermark.current} />
      )}
    </Modal>
  );
}

function LanguageStep({
  lang,
  pickLanguage,
}: {
  lang: LangCode;
  pickLanguage: (code: LangCode) => void;
}) {
  const { t } = useI18n();
  return (
    <div className="adv-section">
      <div className="modal-section-heading">{t.wiz_lang_heading}</div>
      <p className="modal-subtitle">{t.wiz_lang_hint}</p>
      <div className="filter-group" role="group" aria-label={t.wiz_lang_heading}>
        {LANGUAGES.map((l) => (
          <button
            key={l.code}
            className={`filter-toggle${lang === l.code ? " active" : ""}`}
            type="button"
            aria-pressed={lang === l.code}
            onClick={() => pickLanguage(l.code)}
          >
            {l.code === "en" ? "English" : "Русский"}
          </button>
        ))}
      </div>
    </div>
  );
}

function MicrophoneStep({ snap }: { snap: UiSnapshot }) {
  const { t } = useI18n();
  const level = Math.min(1, Math.max(0, snap.metrics.audio_level * 4));
  return (
    <div className="adv-section">
      <div className="modal-section-heading">{t.wiz_mic_heading}</div>
      <p className="modal-subtitle">{t.wiz_mic_hint}</p>
      <select
        className="selector"
        value={snap.selected_device_id ?? ""}
        onChange={(e) => changeDevice(e.target.value)}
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
      </select>
      <div className="wiz-mic-meter-row">
        <span>{t.wiz_mic_level}</span>
        <span
          className="wiz-mic-meter"
          role="meter"
          aria-valuenow={Math.round(level * 100)}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-label={t.wiz_mic_level}
        >
          <span
            className="wiz-mic-meter-fill"
            style={{ width: `${Math.round(level * 100)}%` }}
          />
        </span>
      </div>
    </div>
  );
}

function DownloadRow({
  option,
  label,
  snap,
}: {
  option: ModelDownloadOption;
  label?: string;
  snap: UiSnapshot;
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
  }

  return (
    <div className={`adv-row adv-row-download${label ? "" : " adv-row-download--compact"}`}>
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
            {t.wiz_download}
          </button>
        </>
      )}
    </div>
  );
}

function normalizeModelPath(path: string): string {
  return path.replace(/\\/g, "/").replace(/\/+$/, "");
}

function ModelStep({
  snap,
  draft,
  lang,
  downloads,
  set,
  setDraft,
}: {
  snap: UiSnapshot;
  draft: AppConfig;
  lang: LangCode;
  downloads: ModelDownloadOption[];
  set: (path: string[], value: unknown) => void;
  setDraft: React.Dispatch<React.SetStateAction<AppConfig>>;
}) {
  const { t } = useI18n();
  const models = useModelSuggestions();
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
      return (
        current === install ||
        current.endsWith(`/${o.target_name}`)
      );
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
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dl?.phase, dl?.spec_id, dl?.installed_path]);

  return (
    <div className="adv-section">
      <div className="modal-section-heading">{t.wiz_paths_heading}</div>
      <p className="modal-subtitle">{t.wiz_model_hint}</p>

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
            listId="first-sherpa"
            value={sherpa.model_dir ?? ""}
            suggestions={models.sherpa_folders}
            onChange={(v) => setDraft((d) => setSherpaModelDir(d, v))}
          />
          <ModelPathRow
            label={t.adv_silero}
            listId="first-vad"
            value={vad.model_path ?? ""}
            suggestions={models.vad_onnx}
            onChange={(v) => set(["vad", "model_path"], v.trim() === "" ? null : v)}
          />
        </div>
      )}
    </div>
  );
}

function ProfileStep({
  profiles,
  profileId,
  setProfileId,
}: {
  profiles: ProfileSummary[];
  profileId: string | null;
  setProfileId: (id: string) => void;
}) {
  const { t } = useI18n();
  return (
    <div className="adv-section">
      <div className="modal-section-heading">{t.wiz_profile_heading}</div>
      <p className="modal-subtitle">{t.wiz_profile_hint}</p>
      {profiles.length === 0 && <p className="modal-subtitle">{t.wiz_no_profiles}</p>}
      <div className="wiz-profile-list" role="radiogroup" aria-label={t.wiz_profile_heading}>
        {profiles.map((p) => (
          <label key={p.id} className="wiz-profile-option">
            <input
              type="radio"
              name="wizard-profile"
              checked={profileId === p.id}
              onChange={() => setProfileId(p.id)}
            />
            <span>{p.title ?? p.id}</span>
          </label>
        ))}
      </div>
    </div>
  );
}

function VoiceStep({
  snap,
  lang,
  watermark,
}: {
  snap: UiSnapshot;
  lang: LangCode;
  watermark: number | null;
}) {
  const { t } = useI18n();
  const applying = snap.apply_running;
  const phrase = TEST_PHRASE[lang];

  const fresh = watermark === null ? [] : snap.events.filter((e) => e.id > watermark);
  const interesting = fresh.filter(
    (e) =>
      e.category === "Command" ||
      e.event.type === PIPELINE_EVENT_TYPE.finalText,
  );
  const matched = fresh.some(
    (e) =>
      e.event.type === PIPELINE_EVENT_TYPE.commandBlocked ||
      e.event.type === "command_recognized" ||
      e.event.type === "command_executed",
  );

  return (
    <div className="adv-section">
      <div className="modal-section-heading">{t.wiz_voice_heading}</div>
      {applying ? (
        <p className="modal-subtitle">{t.wiz_voice_applying}</p>
      ) : (
        <>
          <p className="modal-subtitle">{t.wiz_voice_hint(phrase)}</p>
          <p className="modal-subtitle">{t.wiz_voice_explain}</p>
          {snap.last_error && (
            <p className="modal-subtitle wiz-voice-error">{snap.last_error}</p>
          )}
          <div className="log-body wiz-voice-log">
            {interesting.length === 0 ? (
              <div className="log-event">{t.wiz_voice_waiting}</div>
            ) : (
              interesting.slice(-8).map((e) => (
                <div key={e.id} className="log-event">
                  {e.formatted}
                </div>
              ))
            )}
          </div>
          {matched && <p className="modal-subtitle">✓ {t.wiz_voice_matched}</p>}
        </>
      )}
    </div>
  );
}
