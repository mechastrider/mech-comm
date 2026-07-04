import { getCurrentWindow } from "@tauri-apps/api/window";

import { useI18n } from "../i18n";

/// Custom window chrome (the OS title bar is disabled via decorations:false).
/// The bar itself is a Tauri drag region; the buttons drive the window.
export function Titlebar() {
  const { t } = useI18n();
  const win = getCurrentWindow();
  return (
    <div className="app-titlebar" data-tauri-drag-region>
      <span className="app-titlebar-text" data-tauri-drag-region>
        {t.tb_title}
      </span>
      <div className="app-titlebar-buttons">
        <button
          aria-label={t.tb_minimize_aria}
          className="win-btn"
          title={t.tb_minimize}
          type="button"
          onClick={() => win.minimize()}
        >
          <svg aria-hidden="true" viewBox="0 0 16 16"><path d="M3 11.5h10" /></svg>
        </button>
        <button
          aria-label={t.tb_maximize_aria}
          className="win-btn"
          title={t.tb_maximize}
          type="button"
          onClick={() => win.toggleMaximize()}
        >
          <svg aria-hidden="true" viewBox="0 0 16 16"><rect x="3.5" y="3.5" width="9" height="9" /></svg>
        </button>
        <button
          aria-label={t.tb_close_aria}
          className="win-btn win-btn-close"
          title={t.tb_close}
          type="button"
          onClick={() => win.close()}
        >
          <svg aria-hidden="true" viewBox="0 0 16 16"><path d="m4 4 8 8m0-8-8 8" /></svg>
        </button>
      </div>
    </div>
  );
}
