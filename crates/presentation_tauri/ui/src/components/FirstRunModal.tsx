import { ProfileLoadCard } from "./ProfileLoadCard";
import { profileIsLoading } from "../types";
import { useEffect, useRef, useState } from "react";

import {
  applyRiskySettings,
  changeDevice,
  changeProfile,
  completeFirstRun,
  dismissFirstRun,
  listModelDownloads,
  listProfileSummaries,
  startListening,
  stopListening,
  toggleVoiceInput,
  updateFirstRunDraft,
  type ModelDownloadOption,
  type ProfileSummary,
} from "../api";
import { setIn } from "../draft";
import {
  I18nProvider,
  normalizeLang,
  useI18n,
  type Dict,
  type LangCode,
  LANGUAGES,
} from "../i18n";
import { applySherpaLanguageSetup } from "../sherpaSetup";
import type { AppConfig, UiSnapshot } from "../types";
import { PIPELINE_EVENT_TYPE, statusIsRunning } from "../types";
import { Modal } from "./Modal";
import { ModelCatalogPanel } from "./ModelCatalogPanel";
import { WebViewSafeSelect } from "./WebViewSafeSelect";

const STEPS = ["language", "model", "profile", "microphone", "voice"] as const;
type Step = (typeof STEPS)[number];

const TEST_PHRASE: Record<LangCode, string> = {
  en: "squad attack target",
  ru: "отряд атакуй цель",
};

function wizardBlockedHint(
  t: Dict,
  ctx: {
    step: Step;
    isLast: boolean;
    finishDisabled: boolean;
    modelsReady: boolean;
    applyReady: boolean;
    profileReady: boolean;
    profileId: string | null;
    applyRunning: boolean;
    pendingApply: boolean;
  },
): string | null {
  const {
    step,
    isLast,
    finishDisabled,
    modelsReady,
    applyReady,
    profileReady,
    profileId,
    applyRunning,
    pendingApply,
  } = ctx;

  if (step === "model" && !modelsReady) {
    return t.wiz_next_models_not_ready;
  }
  if (step === "profile") {
    if (!modelsReady) return t.wiz_next_models_not_ready;
    if (!profileId) return t.wiz_next_profile_not_selected;
    if (applyRunning || pendingApply) return t.wiz_next_applying;
  }
  if (isLast && finishDisabled) {
    if (applyRunning) return t.wiz_next_applying;
    if (!modelsReady) return t.wiz_finish_models_not_ready;
    if (!applyReady) return t.wiz_finish_not_applied;
    if (!profileReady) return t.wiz_finish_profile_not_ready;
  }
  return null;
}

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
  setDraft,
  pickLanguage,
}: {
  snap: UiSnapshot;
  draft: AppConfig;
  lang: LangCode;
  stepIdx: number;
  setStepIdx: (updater: (i: number) => number) => void;
  step: Step;
  setDraft: React.Dispatch<React.SetStateAction<AppConfig>>;
  pickLanguage: (code: LangCode) => void;
}) {
  const { t } = useI18n();
  const [pendingProfile, setPendingProfile] = useState<{ id: string; generation: number } | null>(null);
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
      if (!profileId || profileIsLoading(snap)) return;
      const generation = snap.profile_load.generation + 1;
      setPendingApplyGeneration(null);
      setPendingProfile({ id: profileId, generation });
      changeProfile(profileId).catch((e) => {
        setPendingProfile(null);
        console.error("change_profile after apply failed", e);
      });
    } else if (typeof apply.state === "object" && "Failed" in apply.state) {
      setPendingApplyGeneration(null);
    }
  }, [
    pendingApplyGeneration,
    profileId,
    setStepIdx,
    snap.settings_apply_status.generation,
    snap.settings_apply_status.state,
    snap.profile_load.phase,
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

  useEffect(() => {
    if (!pendingProfile || profileIsLoading(snap) || snap.profile_load.generation < pendingProfile.generation) return;
    if (snap.profile_load.phase === "ready" && snap.selected_profile === pendingProfile.id) {
      setPendingProfile(null);
      setStepIdx((i) => Math.min(i + 1, STEPS.length - 1));
    } else if (snap.profile_load.phase === "error") {
      setPendingProfile(null);
    }
  }, [pendingProfile, snap.profile_load.phase, snap.profile_load.generation, snap.selected_profile]);

  const goBack = () => {
    if (step === "voice") teardownVoice();
    setStepIdx((i) => Math.max(i - 1, 0));
  };

  const isLast = stepIdx === STEPS.length - 1;
  const modelsReady =
    snap.stt_model_status === "Ready" && snap.vad_model_status === "Ready";
  const applyReady = snap.settings_apply_status.state === "Applied";
  const profileReady = profileId !== null && snap.selected_profile === profileId && !profileIsLoading(snap) && snap.profile_load.phase === "ready";
  const finishDisabled =
    isLast && (!modelsReady || !applyReady || !profileReady || snap.apply_running);
  const nextDisabled =
    (step === "model" && !modelsReady) ||
    (step === "profile" &&
      (!modelsReady ||
        !profileId ||
        pendingApplyGeneration !== null ||
        pendingProfile !== null || profileIsLoading(snap) ||
        snap.apply_running));
  const blockedHint = wizardBlockedHint(t, {
    step,
    isLast,
    finishDisabled,
    modelsReady,
    applyReady,
    profileReady,
    profileId,
    applyRunning: snap.apply_running,
    pendingApply: pendingApplyGeneration !== null,
  });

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
          title={finishDisabled ? (blockedHint ?? undefined) : undefined}
          onClick={finish}
        >
          {t.wiz_finish}
        </button>
      ) : (
        <button
          className="btn-physical btn-start"
          type="button"
          disabled={nextDisabled}
          title={nextDisabled ? (blockedHint ?? undefined) : undefined}
          onClick={goNext}
        >
          {t.wiz_next}
        </button>
      )}
      <button className="btn-physical" type="button" onClick={dismiss}>
        {t.wiz_setup_later}
      </button>
      {blockedHint && <span className="wizard-footer-hint">{blockedHint}</span>}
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
        <ModelCatalogPanel
          snap={snap}
          draft={draft}
          lang={lang}
          downloads={downloads}
          setDraft={setDraft}
          listIdPrefix="first"
        />
      )}
      {step === "profile" && (
        <>
        <ProfileLoadCard snap={snap} />
        <ProfileStep
          profiles={profiles}
          profileId={profileId}
          setProfileId={setProfileId}
          disabled={snap.apply_running || profileIsLoading(snap) || pendingProfile !== null || pendingApplyGeneration !== null}
        />
        </>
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

function ProfileStep({
  profiles,
  profileId,
  setProfileId,
  disabled,
}: {
  disabled: boolean;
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
              disabled={disabled}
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
