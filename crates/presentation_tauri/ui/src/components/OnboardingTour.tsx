import { useCallback, useEffect, useLayoutEffect, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";

import { completeOnboardingTour } from "../api";
import { useI18n } from "../i18n";

const TOUR_STEPS = [
  "start-comms",
  "voice-monitor",
  "command-profile",
  "event-log",
  "advanced-settings",
] as const;

type TourStepId = (typeof TOUR_STEPS)[number];

interface SpotlightRect {
  top: number;
  left: number;
  width: number;
  height: number;
}

function stepCopy(
  id: TourStepId,
  t: ReturnType<typeof useI18n>["t"],
): { title: string; body: string } {
  switch (id) {
    case "start-comms":
      return { title: t.tour_start_title, body: t.tour_start_body };
    case "voice-monitor":
      return { title: t.tour_voice_title, body: t.tour_voice_body };
    case "command-profile":
      return { title: t.tour_profile_title, body: t.tour_profile_body };
    case "event-log":
      return { title: t.tour_log_title, body: t.tour_log_body };
    case "advanced-settings":
      return { title: t.tour_advanced_title, body: t.tour_advanced_body };
    default: {
      const _exhaustive: never = id;
      return _exhaustive;
    }
  }
}

function measureTarget(selector: string): SpotlightRect | null {
  const el = document.querySelector(`[data-tour="${selector}"]`);
  if (!(el instanceof HTMLElement)) return null;
  const r = el.getBoundingClientRect();
  if (r.width <= 0 || r.height <= 0) return null;
  const pad = 6;
  return {
    top: Math.max(0, r.top - pad),
    left: Math.max(0, r.left - pad),
    width: r.width + pad * 2,
    height: r.height + pad * 2,
  };
}

/// Post-setup coachmark tour: spotlight + tip card with Next / Skip.
export function OnboardingTour({ onDone }: { onDone: () => void }) {
  const { t } = useI18n();
  const [stepIdx, setStepIdx] = useState(0);
  const [rect, setRect] = useState<SpotlightRect | null>(null);
  const [closing, setClosing] = useState(false);
  const stepId = TOUR_STEPS[stepIdx]!;
  const copy = stepCopy(stepId, t);
  const isLast = stepIdx === TOUR_STEPS.length - 1;

  const finish = useCallback(() => {
    if (closing) return;
    // Hide immediately so unmount/remount races cannot flash step 1.
    setClosing(true);
    completeOnboardingTour().catch((e) =>
      console.error("complete_onboarding_tour failed", e),
    );
    onDone();
  }, [closing, onDone]);

  const refresh = useCallback(() => {
    setRect(measureTarget(stepId));
  }, [stepId]);

  useLayoutEffect(() => {
    refresh();
  }, [refresh]);

  useEffect(() => {
    window.addEventListener("resize", refresh);
    return () => window.removeEventListener("resize", refresh);
  }, [refresh]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        finish();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [finish]);

  const tipStyle = tipPosition(rect);

  if (closing) return null;

  return createPortal(
    <div className="tour-overlay" role="dialog" aria-modal="true" aria-label={t.tour_aria}>
      <div className="tour-backdrop" aria-hidden="true" />
      {rect && (
        <div
          className="tour-spotlight"
          style={{
            top: rect.top,
            left: rect.left,
            width: rect.width,
            height: rect.height,
          }}
        />
      )}
      <div className="tour-tip" style={tipStyle}>
        <div className="tour-tip-meta">
          {t.tour_step_of(stepIdx + 1, TOUR_STEPS.length)}
        </div>
        <h3 className="tour-tip-title">{copy.title}</h3>
        <p className="tour-tip-body">{copy.body}</p>
        <div className="tour-tip-actions">
          <button className="btn-physical" type="button" onClick={finish}>
            {t.tour_skip}
          </button>
          {isLast ? (
            <button className="btn-physical btn-start" type="button" onClick={finish}>
              {t.tour_done}
            </button>
          ) : (
            <button
              className="btn-physical btn-start"
              type="button"
              onClick={() => setStepIdx((i) => Math.min(i + 1, TOUR_STEPS.length - 1))}
            >
              {t.tour_next}
            </button>
          )}
        </div>
      </div>
    </div>,
    document.body,
  );
}

function tipPosition(rect: SpotlightRect | null): CSSProperties {
  if (!rect) {
    return { top: "50%", left: "50%", transform: "translate(-50%, -50%)" };
  }
  const tipWidth = 320;
  const gap = 12;
  const below = rect.top + rect.height + gap;
  const spaceBelow = window.innerHeight - below;
  const top =
    spaceBelow < 160 && rect.top > 180
      ? Math.max(12, rect.top - gap - 160)
      : Math.min(below, window.innerHeight - 180);
  let left = rect.left;
  if (left + tipWidth > window.innerWidth - 12) {
    left = Math.max(12, window.innerWidth - tipWidth - 12);
  }
  return { top, left };
}
