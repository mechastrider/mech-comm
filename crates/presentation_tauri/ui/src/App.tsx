import { useEffect, useRef, useState } from "react";

import { cancelAdvancedSettings } from "./api";
import { AdvancedSettingsModal } from "./components/AdvancedSettingsModal";
import { RelayProvider } from "./components/CommRelay";
import { EventLog } from "./components/EventLog";
import { ErrorBanner } from "./components/ErrorBanner";
import { FirstRunModal } from "./components/FirstRunModal";
import { OnboardingTour } from "./components/OnboardingTour";
import { SidePanel } from "./components/SidePanel";
import { StatusBar } from "./components/StatusBar";
import { Titlebar } from "./components/Titlebar";
import { TopControls } from "./components/TopControls";
import { CommandReferenceScreen } from "./components/CommandReferenceScreen";
import { I18nProvider, normalizeLang, useI18n, type LangCode } from "./i18n";
import { useSnapshot } from "./store";
import { profileIsLoading, type UiSnapshot } from "./types";

const FUNCTION_KEYS = new Set(
  Array.from({ length: 24 }, (_, index) => `F${index + 1}`),
);

export function App() {
  const snap = useSnapshot();
  // The boot splash (no snapshot yet) renders with the default "en".
  const lang: LangCode = snap
    ? normalizeLang(snap.settings_draft?.language)
    : "en";
  return (
    <I18nProvider lang={lang}>
      <AppContent snap={snap} />
    </I18nProvider>
  );
}

function AppContent({ snap }: { snap: UiSnapshot | null }) {
  const { t, lang } = useI18n();
  const [referenceOpen, setReferenceOpen] = useState(false);
  const [referenceVisited, setReferenceVisited] = useState(false);
  const referenceOpener = useRef<HTMLButtonElement | null>(null);
  const referenceBusy = snap ? profileIsLoading(snap) || snap.apply_running : false;
  const closeReference = () => {
    setReferenceOpen(false);
    requestAnimationFrame(() => referenceOpener.current?.focus({ preventScroll: true }));
  };
  const advancedOpen = snap?.advanced_settings_open ?? false;
  const firstRunOpen = snap?.first_run_wizard_open ?? false;
  const tourCompleted = Boolean(snap?.settings_draft?.ui?.onboarding_tour_completed);
  const firstRunCompleted = Boolean(snap?.settings_draft?.ui?.first_run_completed);
  const [tourOpen, setTourOpen] = useState(false);
  const prevWizardOpen = useRef(firstRunOpen);
  // Prevent remount (step 0 flash) while persist catches up after Skip/Done.
  const tourFinishedRef = useRef(false);

  // After wizard closes (finish or "set up later"), start the coachmark tour.
  useEffect(() => {
    const wasOpen = prevWizardOpen.current;
    prevWizardOpen.current = firstRunOpen;
    if (
      wasOpen &&
      !firstRunOpen &&
      !tourCompleted &&
      !tourFinishedRef.current
    ) {
      setTourOpen(true);
    }
  }, [firstRunOpen, tourCompleted]);

  // Returning user: first-run already done, tour not yet.
  useEffect(() => {
    if (
      !snap ||
      firstRunOpen ||
      tourCompleted ||
      tourOpen ||
      tourFinishedRef.current
    ) {
      return;
    }
    if (firstRunCompleted) {
      setTourOpen(true);
    }
  }, [snap, firstRunOpen, firstRunCompleted, tourCompleted, tourOpen]);

  useEffect(() => {
    if (tourCompleted) {
      tourFinishedRef.current = true;
      setTourOpen(false);
    }
  }, [tourCompleted]);

  const closeTour = () => {
    tourFinishedRef.current = true;
    setTourOpen(false);
  };

  // WebView browser accelerators conflict with the game's F-key bindings.
  // Escape closes advanced settings (first-run is blocking — no Escape dismiss).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (FUNCTION_KEYS.has(e.key) || FUNCTION_KEYS.has(e.code)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        return;
      }
      if (e.key !== "Escape") return;
      if (firstRunOpen || tourOpen) return;
      if (advancedOpen) cancelAdvancedSettings();
      else if (referenceOpen && !document.querySelector('dialog[open], [role="dialog"]')) closeReference();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [advancedOpen, firstRunOpen, tourOpen, referenceOpen]);

  return (
    <div className="bezel">
      <a className="skip-link" href={referenceOpen ? "#command-reference" : "#main-console"}>{t.app_skip_link}</a>
      <Titlebar />
      {snap ? (
        <RelayProvider>
          {snap.last_error && <ErrorBanner message={snap.last_error} />}
          <div className="console-view" hidden={referenceOpen}>
            <TopControls snap={snap} />
            <main className="main-area" id="main-console" tabIndex={-1}>
              <EventLog snap={snap} />
              <SidePanel snap={snap} onOpenReference={button => {
                referenceOpener.current = button;
                setReferenceVisited(true);
                setReferenceOpen(true);
              }} />
            </main>
          </div>
          {referenceVisited && !referenceBusy && snap.selected_profile && (
            <CommandReferenceScreen
              key={JSON.stringify([snap.selected_profile, snap.profile_load?.generation, lang])}
              active={referenceOpen} profileId={snap.selected_profile} onBack={closeReference} />
          )}
          {referenceOpen && (referenceBusy || !snap.selected_profile) && (
            <main id="command-reference" className="reference-state" tabIndex={-1}>
              <p role="status">{referenceBusy ? t.ref_loading : t.ref_unavailable}</p>
              <button type="button" className="btn-physical" onClick={closeReference}>← {t.ref_back}</button>
            </main>
          )}
          <StatusBar snap={snap} />
          {advancedOpen && <AdvancedSettingsModal snap={snap} />}
          {firstRunOpen && <FirstRunModal snap={snap} />}
          {tourOpen && !firstRunOpen && (
            <OnboardingTour onDone={closeTour} />
          )}
        </RelayProvider>
      ) : (
        <div className="boot-splash">{t.app_boot}</div>
      )}
    </div>
  );
}
