import { dismissLastError } from "../api";
import { useI18n } from "../i18n";

/// Dismissible error banner, shown when the controller reports a recoverable
/// error. Mirrors egui `show_error_banner_panel`.
export function ErrorBanner({ message }: { message: string }) {
  const { t } = useI18n();
  return (
    <div className="error-banner" role="alert">
      <svg className="error-icon" aria-hidden="true" viewBox="0 0 24 24">
        <path d="M12 3 2.7 20h18.6L12 3Z" />
        <path d="M12 9v5m0 3v.01" />
      </svg>
      <span className="error-text">{message}</span>
      <button className="btn-physical" type="button" onClick={() => dismissLastError()}>
        {t.err_dismiss}
      </button>
    </div>
  );
}
