import { useEffect } from "react";

import { cancelAdvancedSettings, closeFirstRun } from "./api";
import { AdvancedSettingsModal } from "./components/AdvancedSettingsModal";
import { EventLog } from "./components/EventLog";
import { ErrorBanner } from "./components/ErrorBanner";
import { FirstRunModal } from "./components/FirstRunModal";
import { SidePanel } from "./components/SidePanel";
import { StatusBar } from "./components/StatusBar";
import { Titlebar } from "./components/Titlebar";
import { TopControls } from "./components/TopControls";
import { useSnapshot } from "./store";

const FUNCTION_KEYS = new Set(
  Array.from({ length: 24 }, (_, index) => `F${index + 1}`),
);

export function App() {
  const snap = useSnapshot();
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
      if (firstRunOpen) closeFirstRun();
      else if (advancedOpen) cancelAdvancedSettings();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [advancedOpen, firstRunOpen]);

  return (
    <div className="bezel">
      <Titlebar />
      {snap ? (
        <>
          <TopControls snap={snap} />
          {snap.last_error && <ErrorBanner message={snap.last_error} />}
          <div className="main-area">
            <EventLog snap={snap} />
            <SidePanel snap={snap} />
          </div>
          <StatusBar snap={snap} />
          {advancedOpen && <AdvancedSettingsModal snap={snap} />}
          {firstRunOpen && <FirstRunModal snap={snap} />}
        </>
      ) : (
        <div className="boot-splash">INITIALIZING TACTICAL CONSOLE…</div>
      )}
    </div>
  );
}
