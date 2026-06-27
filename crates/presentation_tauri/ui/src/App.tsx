import { EventLog } from "./components/EventLog";
import { ErrorBanner } from "./components/ErrorBanner";
import { SidePanel } from "./components/SidePanel";
import { StatusBar } from "./components/StatusBar";
import { Titlebar } from "./components/Titlebar";
import { TopControls } from "./components/TopControls";
import { useSnapshot } from "./store";

export function App() {
  const snap = useSnapshot();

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
        </>
      ) : (
        <div className="boot-splash">INITIALIZING TACTICAL CONSOLE…</div>
      )}
    </div>
  );
}
