import { useEffect, useRef, useState } from "react";

import { changeProfile } from "../api";
import { useI18n } from "../i18n";
import { profileIsLoading, type UiSnapshot } from "../types";

export function ProfileLoadCard({ snap }: { snap: UiSnapshot }) {
  const { t } = useI18n();
  const load = snap.profile_load;
  const busy = profileIsLoading(snap);
  const shown = useRef(false);
  const [visible, setVisible] = useState(false);
  const [longWait, setLongWait] = useState(false);
  const [retryPending, setRetryPending] = useState(false);
  const [retryError, setRetryError] = useState<string | null>(null);

  useEffect(() => {
    setLongWait(false);
    setRetryPending(false);
    setRetryError(null);
    if (!busy) return;
    setVisible(false);
    shown.current = false;
    const show = window.setTimeout(() => { shown.current = true; setVisible(true); }, 200);
    const hint = window.setTimeout(() => setLongWait(true), 8000);
    return () => { window.clearTimeout(show); window.clearTimeout(hint); };
  }, [load.generation, busy]);

  useEffect(() => {
    if (load.phase !== "ready") return;
    setVisible(shown.current);
    const done = window.setTimeout(() => setVisible(false), 2000);
    return () => window.clearTimeout(done);
  }, [load.phase, load.generation]);

  const failed = load.phase === "error";
  if (!visible && !failed) return null;
  const label = failed ? t.profile_failed : load.phase === "ready" ? t.profile_ready : load.phase === "loading" ? t.profile_loading : t.profile_preparing;
  const retry = async () => {
    if (!load.profile_id || retryPending) return;
    setRetryPending(true);
    setRetryError(null);
    try { await changeProfile(load.profile_id); }
    catch (error) { setRetryError(String(error)); }
    finally { setRetryPending(false); }
  };

  return (
    <div className={`profile-load-card profile-load-card--${load.phase}`}>
      <div className="profile-load-title">{load.title ?? load.profile_id}</div>
      <div role="status" className="profile-load-status">
        <span aria-hidden="true" className={`light light-${failed ? "red" : busy ? "yellow" : "green"}`} />
        {label}
      </div>
      {busy && <>
        <progress className="profile-load-progress" aria-label={label} />
        <p>{t.profile_paused}</p>
        {longWait && <p>{t.profile_long_wait}</p>}
      </>}
      {failed && <>
        <button type="button" className="btn-physical btn-amber" disabled={retryPending || snap.apply_running} onClick={retry}>{t.profile_retry}</button>
        <details><summary>{t.profile_details}</summary><p>{retryError ?? load.error}</p></details>
      </>}
    </div>
  );
}
