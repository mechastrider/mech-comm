import { useEffect, useMemo, useRef, useState } from "react";

import {
  applyRiskySettings,
  cancelModelDownload,
  changeDevice,
  changeLanguage,
  changeProfile,
  closeFirstRun,
  completeFirstRun,
  listModelDownloads,
  listProfileSummaries,
  startListening,
  startModelDownload,
  stopListening,
  toggleVoiceInput,
  type ModelDownloadOption,
  type ProfileSummary,
} from "../api";
import { setIn } from "../draft";
import { I18nProvider, normalizeLang, useI18n, type Dict, type LangCode, LANGUAGES } from "../i18n";
import { useModelSuggestions } from "../store";
import type { AppConfig, SttModelStatus, UiSnapshot } from "../types";
import { PIPELINE_EVENT_TYPE, statusIsRunning } from "../types";
import { Modal, ModelPathRow } from "./Modal";

function modelStatusLabel(status: SttModelStatus, t: Dict): string {
  switch (status) {
    case "Checking":
      return t.wiz_model_checking;
    case "Ready":
      return t.wiz_model_ready;
    case "NotInstalled":
      return t.wiz_model_not_installed;
    case "Broken":
      return t.wiz_model_broken;
    default:
      return t.wiz_model_unknown;
  }
}

const SHERPA_MODES = [
  "streaming_transducer",
  "offline_transducer",
  "offline_sense_voice",
];

const STEPS = ["language", "microphone", "model", "profile", "voice"] as const;
type Step = (typeof STEPS)[number];

const TEST_PHRASE: Record<LangCode, string> = {
  en: "everyone attack my target",
  ru: "весь отряд атакуй",
};

/// First-run wizard: language → microphone → STT model (with in-app
/// download) → game profile → live voice check. FINISH applies the draft
/// and marks setup complete; SKIP dismisses at any step.
export function FirstRunModal({ snap }: { snap: UiSnapshot }) {
  const seed = snap.first_run_draft ?? snap.settings_draft;
  const [draft, setDraft] = useState<AppConfig>(() => structuredClone(seed));
  const [lang, setLang] = useState<LangCode>(() => normalizeLang(seed.language));
  const [stepIdx, setStepIdx] = useState(0);
  const step: Step = STEPS[stepIdx];

  const set = (path: string[], value: unknown) =>
    setDraft((d) => setIn(d, path, value));

  const pickLanguage = (code: LangCode) => {
    setLang(code);
    setDraft((d) => {
      let next = setIn(d, ["language"], code);
      next = setIn(next, ["stt", "language"], code);
      return setIn(next, ["stt", "sherpa", "language"], code);
    });
  };

  // The wizard renders in its locally chosen language immediately; the
  // config-level switch applies later with the rest of the draft.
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
  // Voice-check bookkeeping: which log events belong to the check, and
  // whether we muted the command channel ourselves (restore on exit).
  const watermark = useRef<number | null>(null);
  const mutedByWizard = useRef(false);
  const voiceStarted = useRef(false);

  useEffect(() => {
    listProfileSummaries()
      .then(setProfiles)
      .catch((e) => console.error("list_profile_summaries failed", e));
    listModelDownloads()
      .then(setDownloads)
      .catch((e) => console.error("list_model_downloads failed", e));
  }, []);

  // Microphone and voice steps run the audio pipeline; stop it when the
  // step is left (the voice step keeps it running until FINISH/SKIP).
  useEffect(() => {
    if (step === "microphone") {
      startListening();
      return () => {
        stopListening();
      };
    }
    return undefined;
  }, [step]);

  // Voice check: wait for the apply job to finish, then activate the
  // chosen profile, mute keyboard output, and start listening.
  useEffect(() => {
    if (step !== "voice") return undefined;
    if (snap.apply_running || voiceStarted.current) return undefined;
    voiceStarted.current = true;
    if (profileId) changeProfile(profileId);
    if (snap.voice_input_enabled) {
      mutedByWizard.current = true;
      toggleVoiceInput();
    }
    watermark.current = null;
    startListening();
    return undefined;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step, snap.apply_running]);

  // Record the newest event id when the voice pipeline comes up, so only
  // fresh recognitions count as check results.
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

  // Escape closes the wizard without going through skip(); make sure the
  // voice-check pipeline and the muted channel are restored on unmount.
  useEffect(() => teardownVoice, []);

  const finish = () => {
    teardownVoice();
    let final = draft;
    if (profileId) final = setIn(final, ["active_profile_id"], profileId);
    completeFirstRun(final);
  };

  const skip = () => {
    teardownVoice();
    closeFirstRun();
  };

  const goNext = () => {
    if (step === "language" && normalizeLang(snap.settings_draft.language) !== lang) {
      // Apply the language early so profiles/UI outside the wizard match;
      // model/profile steps then operate on the right variants.
      changeLanguage(lang);
    }
    if (step === "profile") {
      // Entering the voice check: push the draft through the risky-apply
      // pipeline (STT/VAD swap); the voice effect waits for completion.
      voiceStarted.current = false;
      applyRiskySettings(draft);
    }
    setStepIdx((i) => Math.min(i + 1, STEPS.length - 1));
  };

  const goBack = () => {
    if (step === "voice") teardownVoice();
    setStepIdx((i) => Math.max(i - 1, 0));
  };

  const isLast = stepIdx === STEPS.length - 1;
  const footer = (
    <>
      {stepIdx > 0 && (
        <button className="btn-physical" onClick={goBack}>
          {t.wiz_back}
        </button>
      )}
      {isLast ? (
        <button className="btn-physical btn-start" onClick={finish}>
          {t.wiz_finish}
        </button>
      ) : (
        <button className="btn-physical btn-start" onClick={goNext}>
          {t.wiz_next}
        </button>
      )}
      <button className="btn-physical" onClick={skip}>
        {t.wiz_skip}
      </button>
    </>
  );

  return (
    <Modal
      title={t.wiz_title}
      subtitle={`${t.wiz_step_of(stepIdx + 1, STEPS.length)}`}
      onClose={skip}
      footer={footer}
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
      <div className="row" style={{ marginTop: 8 }}>
        <span>{t.wiz_mic_level}</span>
        <span
          role="meter"
          aria-valuenow={Math.round(level * 100)}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-label={t.wiz_mic_level}
          style={{
            flex: 1,
            height: 10,
            marginLeft: 8,
            background: "rgba(255,255,255,0.08)",
            border: "1px solid rgba(255,255,255,0.2)",
          }}
        >
          <span
            style={{
              display: "block",
              width: `${Math.round(level * 100)}%`,
              height: "100%",
              background: level > 0.05 ? "var(--green, #37d67a)" : "transparent",
              transition: "width 60ms linear",
            }}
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
  label: string;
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
    <div className="adv-row">
      <label>{label}</label>
      {activePhase ? (
        <>
          <span className="val">{status}</span>
          <button className="btn-physical" onClick={() => cancelModelDownload()}>
            {t.wiz_download_cancel}
          </button>
        </>
      ) : (
        <>
          {status && <span className="val">{status}</span>}
          <button
            className="btn-physical"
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
  const stt = draft.stt ?? {};
  const sherpa = stt.sherpa ?? {};
  const vad = draft.vad ?? {};

  const sttOption = useMemo(
    () =>
      downloads.find((d) => d.engine === "vosk" && d.language === lang) ?? null,
    [downloads, lang],
  );
  const vadOption = useMemo(
    () => downloads.find((d) => d.engine === null) ?? null,
    [downloads],
  );

  // When a download completes, point the draft at the installed path.
  const dl = snap.model_download;
  useEffect(() => {
    if (!dl || dl.phase !== "done" || !dl.installed_path) return;
    const path = dl.installed_path;
    if (sttOption && dl.spec_id === sttOption.id) {
      setDraft((d) => setIn(d, ["stt", "model_path"], path));
    } else if (vadOption && dl.spec_id === vadOption.id) {
      setDraft((d) => setIn(d, ["vad", "model_path"], path));
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dl?.phase, dl?.spec_id, dl?.installed_path]);

  const showDownloads = downloads.length > 0 && (stt.engine ?? "vosk") === "vosk";

  return (
    <div className="adv-section">
      <div className="modal-section-heading">{t.wiz_paths_heading}</div>
      <p className="modal-subtitle">{t.wiz_model_hint}</p>
      <div className="adv-row">
        <label>{t.side_engine}</label>
        <select
          className="selector"
          value={stt.engine ?? "vosk"}
          onChange={(e) => set(["stt", "engine"], e.target.value)}
        >
          <option value="vosk">vosk</option>
          <option value="sherpa">sherpa</option>
        </select>
      </div>

      {showDownloads && (
        <>
          {sttOption && (
            <DownloadRow
              option={sttOption}
              label={t.wiz_download_stt(
                sttOption.target_name,
                Math.round(sttOption.approx_bytes / 1_000_000),
              )}
              snap={snap}
            />
          )}
          {vadOption && (
            <DownloadRow
              option={vadOption}
              label={t.wiz_download_vad(vadOption.target_name)}
              snap={snap}
            />
          )}
        </>
      )}

      <div className="modal-section-heading" style={{ marginTop: 12 }}>
        {t.wiz_manual_paths}
      </div>
      {stt.engine === "sherpa" ? (
        <>
          <div className="adv-row">
            <label>{t.side_mode}</label>
            <select
              className="selector"
              value={sherpa.mode ?? SHERPA_MODES[0]}
              onChange={(e) => set(["stt", "sherpa", "mode"], e.target.value)}
            >
              {SHERPA_MODES.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
            </select>
          </div>
          <ModelPathRow
            label={t.side_sherpa_dir}
            listId="first-sherpa"
            value={sherpa.model_dir ?? ""}
            suggestions={models.sherpa_folders}
            onChange={(v) => set(["stt", "sherpa", "model_dir"], v)}
          />
        </>
      ) : (
        <ModelPathRow
          label={t.side_vosk_folder}
          listId="first-vosk"
          value={stt.model_path ?? ""}
          suggestions={models.vosk_folders}
          onChange={(v) => set(["stt", "model_path"], v)}
        />
      )}
      <ModelPathRow
        label={t.adv_silero}
        listId="first-vad"
        value={vad.model_path ?? ""}
        suggestions={models.vad_onnx}
        onChange={(v) => set(["vad", "model_path"], v.trim() === "" ? null : v)}
      />

      <div className="row" style={{ marginTop: 8 }}>
        <span>{t.wiz_model_status}</span>
        <span className="val">{modelStatusLabel(snap.stt_model_status, t)}</span>
      </div>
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
      <div role="radiogroup" aria-label={t.wiz_profile_heading}>
        {profiles.map((p) => (
          <label key={p.id} className="row" style={{ cursor: "pointer" }}>
            <input
              type="radio"
              name="wizard-profile"
              checked={profileId === p.id}
              onChange={() => setProfileId(p.id)}
            />
            <span style={{ marginLeft: 6 }}>{p.title ?? p.id}</span>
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
          <div className="log-body" style={{ maxHeight: 140, overflowY: "auto" }}>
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
