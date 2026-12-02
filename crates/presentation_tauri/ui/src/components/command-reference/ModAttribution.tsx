import { useState } from "react";
import links from "../../../../mod-links.json";
import { openExternalUrl } from "../../api";
import { useI18n } from "../../i18n";

export function ModAttribution({ name }: { name: string }) {
  const { t } = useI18n();
  const [failed, setFailed] = useState(false);
  async function open(url: string) {
    setFailed(false);
    try {
      await openExternalUrl(url);
    } catch {
      setFailed(true);
    }
  }
  return (
    <>
      <div className="reference-mod-links">
        <span className="reference-mod">{t.ref_mod} · {name}</span>
        {links.filter(link => link.modName === name).map(({ platform, url }) => (
          <a key={url} className="reference-platform" href={url}
            title={`${name} — ${platform}`} aria-label={`${name} — ${platform}`}
            onClick={event => { event.preventDefault(); void open(url); }}>
            <svg viewBox="0 0 24 24" aria-hidden="true">
              {platform === "Steam Workshop" ? <>
                <circle cx="16.5" cy="7.5" r="4.3" /><circle cx="16.5" cy="7.5" r="2" />
                <path d="m2 13 6 2.5a3 3 0 1 1-2 2L2 16m8-3 3.2-4.1m.1 6.4 4.5-3.8" />
              </> : <path d="m3 17 4-11h4l3 7 3-7h4l-4 12h-4l-3-7-3 7H3z" />}
            </svg>
          </a>
        ))}
      </div>
      {failed && <p role="status">{t.about_open_failed}</p>}
    </>
  );
}
