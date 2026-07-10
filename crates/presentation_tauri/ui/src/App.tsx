import { useEffect } from "react";

import { cancelAdvancedSettings, dismissFirstRun } from "./api";
import { AdvancedSettingsModal } from "./components/AdvancedSettingsModal";
import { EventLog } from "./components/EventLog";
import { ErrorBanner } from "./components/ErrorBanner";
import { FirstRunModal } from "./components/FirstRunModal";
import { SidePanel } from "./components/SidePanel";
import { StatusBar } from "./components/StatusBar";
import { Titlebar } from "./components/Titlebar";
import { TopControls } from "./components/TopControls";
import { I18nProvider, normalizeLang, useI18n, type LangCode } from "./i18n";
import { useSnapshot } from "./store";
import type { UiSnapshot } from "./types";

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
  const { t } = useI18n();
  const advancedOpen = snap?.advanced_settings_open ?? false;
  const firstRunOpen = snap?.first_run_wizard_open ?? false;

  // WebView browser accelerators conflict with the game's F-key bindings.
  // Escape still closes the top-most modal (first-run takes precedence).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (FUNCTION_KEYS.has(e.key) || FUNCTION_KEYS.has(e.code)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        return;
      }
      if (e.key !== "Escape") return;
      if (firstRunOpen) dismissFirstRun();
      else if (advancedOpen) cancelAdvancedSettings();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [advancedOpen, firstRunOpen]);

  return (
    <div className="bezel">
      <a className="skip-link" href="#main-console">{t.app_skip_link}</a>
      <Titlebar />
      {snap ? (
        <>
          <TopControls snap={snap} />
          {snap.last_error && <ErrorBanner message={snap.last_error} />}
          <main className="main-area" id="main-console" tabIndex={-1}>
            <EventLog snap={snap} />
            <SidePanel snap={snap} />
          </main>
          <StatusBar snap={snap} />
          {advancedOpen && <AdvancedSettingsModal snap={snap} />}
          {firstRunOpen && <FirstRunModal snap={snap} />}
        </>
      ) : (
        <div className="boot-splash">{t.app_boot}</div>
      )}
    </div>
  );
}
