import { getCurrentWindow } from "@tauri-apps/api/window";

/// Custom window chrome (the OS title bar is disabled via decorations:false).
/// The bar itself is a Tauri drag region; the buttons drive the window.
export function Titlebar() {
  const win = getCurrentWindow();
  return (
    <div className="app-titlebar" data-tauri-drag-region>
      <span className="app-titlebar-text" data-tauri-drag-region>
        MECH-COMM :: TACTICAL CONSOLE
      </span>
      <div className="app-titlebar-buttons">
        <button
          className="win-btn"
          title="Minimize"
          onClick={() => win.minimize()}
        >
          _
        </button>
        <button
          className="win-btn"
          title="Maximize"
          onClick={() => win.toggleMaximize()}
        >
          □
        </button>
        <button
          className="win-btn win-btn-close"
          title="Close"
          onClick={() => win.close()}
        >
          ✕
        </button>
      </div>
    </div>
  );
}
