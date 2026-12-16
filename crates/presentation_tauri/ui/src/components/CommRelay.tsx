import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useI18n } from "../i18n";
import { Modal } from "./Modal";
import "./comm-relay.css";

type Settings = {
  enabled: boolean;
  server: string;
  keyword: string;
  by_name: boolean;
};
type Failure = { code: string; retry_after_ms?: number };
type Relay = {
  settings: Settings;
  connected: boolean;
  ready: boolean;
  checking: boolean;
  muted: boolean;
  state: string;
  synced: number | null;
  error: Failure | null;
  characters: { id: string; name: string; voice_names: string[] }[];
  entries: {
    id: string;
    state: string;
    name: string;
    text: string;
    error: Failure | null;
  }[];
};

export function CommRelay() {
  const {
    t: { relay: t },
    lang,
  } = useI18n();
  const [view, setView] = useState<Relay | null>(null);
  const [draft, setDraft] = useState<Settings | null>(null);
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<Failure | null>(null);

  useEffect(() => {
    let active = true;
    let timer: number;
    async function poll() {
      try {
        const next = await invoke<Relay | null>("relay_snapshot");
        if (active) setView(next);
        if (!next) return;
      } catch {
        if (active) setError({ code: "unavailable" });
      }
      if (active) timer = window.setTimeout(poll, 500);
    }
    void poll();
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, []);

  if (!view) return null;
  const label = (code: string) =>
    Object.prototype.hasOwnProperty.call(t, code)
      ? t[code as keyof typeof t]
      : t.unavailable;
  const reason = (e: Failure) =>
    label(e.code) +
    (e.retry_after_ms
      ? ` · ${Math.ceil(e.retry_after_ms / 1000)} ${t.seconds}`
      : "");
  const enabled = view.settings.enabled;
  const status = (() => {
    if (!enabled) return t.off;
    if (view.muted) return t.muted;
    if (view.checking) return t.checking;
    if (view.ready) return t.ready;
    if (view.state) return label(view.state);
    return view.error ? reason(view.error) : t.checking;
  })();
  const run = async (action: string) => {
    setBusy(true);
    setError(null);
    try {
      if (action === "save") {
        await invoke("relay_configure", { settings: draft, token });
        setToken("");
      } else {
        await invoke("relay_control", { action });
      }
      setView(await invoke<Relay>("relay_snapshot"));
    } catch (e) {
      setError((e as Failure)?.code ? (e as Failure) : { code: "unavailable" });
    } finally {
      setBusy(false);
    }
  };
  const last = view.entries[view.entries.length - 1];
  const dirty =
    token !== "" || JSON.stringify(draft) !== JSON.stringify(view.settings);

  return (
    <>
      <div className="relay-strip">
        <button
          type="button"
          className="filter-toggle"
          onClick={() => setDraft(view.settings)}
        >
          {t.title} · CommRelay · {status}
        </button>
        {last && (
          <span role="status">
            🎙 <b>{last.name}</b> {last.text} · {label(last.state)}
            {last.error && " · " + reason(last.error)}
          </span>
        )}
      </div>
      {draft && (
        <Modal
          title={t.title}
          subtitle="CommRelay"
          onClose={() => {
            setDraft(null);
            setToken("");
            setError(null);
          }}
          footer={
            <button
              type="button"
              className="btn-physical btn-start"
              disabled={busy || !dirty}
              onClick={() => run("save")}
            >
              {busy ? t.checking : t.save}
            </button>
          }
        >
          <section className="relay-card">
            <h3>CommRelay · {status}</h3>
            <p>{t.experimental}</p>
            <label>
              <input
                type="checkbox"
                checked={draft.enabled}
                onChange={(e) =>
                  setDraft({ ...draft, enabled: e.target.checked })
                }
              />{" "}
              {t.enable}
            </label>
            <label>
              {t.server}
              <input
                value={draft.server}
                spellCheck={false}
                onChange={(e) => setDraft({ ...draft, server: e.target.value })}
              />
            </label>
            <label>
              {t.token}
              <input
                type="password"
                autoComplete="new-password"
                value={token}
                placeholder={t.keep}
                onChange={(e) => setToken(e.target.value)}
              />
            </label>
            <label>
              {t.activation}
              <select
                value={draft.by_name ? "name" : "keyword"}
                onChange={(e) =>
                  setDraft({ ...draft, by_name: e.target.value === "name" })
                }
              >
                <option value="keyword">{t.phrase}</option>
                <option value="name">{t.name}</option>
              </select>
            </label>
            <label>
              {t.phrase}
              <input
                value={draft.keyword}
                onChange={(e) =>
                  setDraft({ ...draft, keyword: e.target.value })
                }
              />
            </label>
            <div className="relay-actions">
              <button
                type="button"
                className="filter-toggle"
                disabled={!enabled || busy || dirty}
                onClick={() => run("check")}
              >
                {t.check}
              </button>
              <button
                type="button"
                className="filter-toggle"
                disabled={!enabled || busy || dirty}
                onClick={() => run("refresh")}
              >
                {t.refresh}
              </button>
              {enabled && (
                <button
                  type="button"
                  className="filter-toggle"
                  disabled={busy}
                  onClick={() => run(view.muted ? "resume" : "mute")}
                >
                  {view.muted ? t.resume : t.mute}
                </button>
              )}
            </div>
            {enabled && (
              <p role="status">
                {view.checking
                  ? t.checking
                  : view.connected
                    ? t.online
                    : t.offline}{" "}
                · {view.ready ? t.ready : label(view.state)}
              </p>
            )}
            {(error || view.error) && (
              <p role="alert">{reason((error || view.error)!)}</p>
            )}
            <h4>
              {t.characters} · {view.characters.length}
            </h4>
            <p>
              {t.synced} ·{" "}
              {view.synced
                ? new Date(view.synced * 1000).toLocaleString(lang)
                : "—"}
            </p>
            {view.characters.map((c) => (
              <p key={c.id}>
                <b>{c.name}</b> · {c.voice_names.join(", ")}
              </p>
            ))}
            {view.entries
              .slice()
              .reverse()
              .map((e) => (
                <article key={e.id}>
                  🎙 <b>{e.name}</b> · {label(e.state)}{" "}
                  {e.error && reason(e.error)}
                  <p>{e.text}</p>
                </article>
              ))}
          </section>
        </Modal>
      )}
    </>
  );
}
