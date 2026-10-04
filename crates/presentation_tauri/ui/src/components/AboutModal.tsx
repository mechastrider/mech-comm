import { useEffect, useRef, useState, type RefObject } from "react";

import { getAppVersion, openExternalUrl } from "../api";
import { useI18n } from "../i18n";
import { Modal } from "./Modal";

export const SUPPORT_TELEGRAM_URL = "https://t.me/mechastrider_apps/5";
export const PROJECT_GITHUB_URL = "https://github.com/mechastrider/mech-comm";

/// About dialog: app version, privacy note, and support / source links.
export function AboutModal({ onClose }: { onClose: () => void }) {
  const { t } = useI18n();
  const closeRef = useRef<HTMLButtonElement>(null);
  const [version, setVersion] = useState<string | null>(null);
  const [note, setNote] = useState("");

  useEffect(() => {
    let cancelled = false;
    void getAppVersion()
      .then((value) => {
        if (!cancelled) setVersion(value);
      })
      .catch((error) => {
        console.error("get_app_version failed", error);
        if (!cancelled) setVersion(null);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const versionLabel = version ?? t.about_version_unknown;
  const productLine = `Mech-Comm ${versionLabel}`;

  const openLink = async (url: string) => {
    setNote("");
    try {
      await openExternalUrl(url);
    } catch (error) {
      console.error("open_external_url failed", error);
      setNote(t.about_open_failed);
    }
  };

  const copyVersion = async () => {
    setNote("");
    try {
      await navigator.clipboard.writeText(productLine);
      setNote(t.about_copied);
    } catch (error) {
      console.error("copy failed", error);
      setNote(t.about_copy_failed);
    }
  };

  const footer = (
    <>
      <button
        className="btn-physical"
        type="button"
        onClick={() => void copyVersion()}
      >
        {t.about_copy_version}
      </button>
      <button
        className="btn-physical btn-stop"
        ref={closeRef}
        type="button"
        onClick={onClose}
      >
        {t.modal_close}
      </button>
      {note && (
        <span className="save-status" role="status">
          {note}
        </span>
      )}
    </>
  );

  return (
    <Modal
      title={t.about_title}
      subtitle={t.about_subtitle}
      onClose={onClose}
      footer={footer}
      initialFocusRef={closeRef as RefObject<HTMLElement | null>}
      panelClassName="about-modal"
    >
      <div className="about-dialog">
        <div className="about-identity">
          <div className="about-product">Mech-Comm</div>
          <div className="about-version" aria-live="polite">
            {t.about_version(versionLabel)}
          </div>
          <p className="about-status">{t.about_status}</p>
        </div>

        <section className="about-section" aria-labelledby="about-support-heading">
          <h3 className="about-section-title" id="about-support-heading">
            {t.about_support_heading}
          </h3>
          <p className="about-section-body">{t.about_support_body}</p>
          <div className="about-actions">
            <button
              className="btn-physical btn-start about-link-btn"
              type="button"
              onClick={() => void openLink(SUPPORT_TELEGRAM_URL)}
            >
              <span>{t.about_telegram}</span>
              <small>{t.about_telegram_sub}</small>
            </button>
            <button
              className="btn-physical about-link-btn"
              type="button"
              onClick={() => void openLink(PROJECT_GITHUB_URL)}
            >
              <span>{t.about_github}</span>
              <small>{t.about_github_sub}</small>
            </button>
          </div>
        </section>

        <p className="about-license">{t.about_license}</p>
      </div>
    </Modal>
  );
}
