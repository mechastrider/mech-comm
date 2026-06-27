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

export function App() {
  const snap = useSnapshot();
  const advancedOpen = snap?.advanced_settings_open ?? false;
  const firstRunOpen = snap?.first_run_wizard_open ?? false;

  // Escape closes the top-most modal (first-run takes precedence).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (firstRunOpen) closeFirstRun();
      else if (advancedOpen) cancelAdvancedSettings();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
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
