import { dismissLastError } from "../api";

/// Dismissible error banner, shown when the controller reports a recoverable
/// error. Mirrors egui `show_error_banner_panel`.
export function ErrorBanner({ message }: { message: string }) {
  return (
    <div className="error-banner">
      <span className="error-icon">⚠</span>
      <span className="error-text">{message}</span>
      <button className="btn-physical" onClick={() => dismissLastError()}>
        Dismiss
      </button>
    </div>
  );
}
