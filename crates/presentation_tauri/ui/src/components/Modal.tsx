import {
  useEffect,
  useId,
  type ReactNode,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";

import { useI18n } from "../i18n";
import { CloseIcon, IconButton } from "./IconButton";

/// Modal shell: dimmed overlay, bordered panel, header with a close control.
/// Portals to document.body so position:fixed centers against the viewport
/// (WebView2 treats fixed inside .bezel + overflow/isolation as clipped).
export function Modal({
  title,
  subtitle,
  onClose,
  children,
  footer,
  initialFocusRef,
  panelClassName,
  closeOnOverlayClick = true,
  closeOnEscape = true,
  showCloseButton = true,
}: {
  title: string;
  subtitle?: string;
  onClose: () => void;
  children: ReactNode;
  footer: ReactNode;
  initialFocusRef?: RefObject<HTMLElement>;
  panelClassName?: string;
  closeOnOverlayClick?: boolean;
  closeOnEscape?: boolean;
  showCloseButton?: boolean;
}) {
  const { t } = useI18n();
  const titleId = useId();

  useEffect(() => {
    initialFocusRef?.current?.focus();
    const previouslyFocused = document.activeElement as HTMLElement | null;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && closeOnEscape) {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      previouslyFocused?.focus?.();
    };
  }, [initialFocusRef, onClose, closeOnEscape]);

  return createPortal(
    <div
      className="modal-overlay"
      role="presentation"
      onMouseDown={(event) => {
        if (
          closeOnOverlayClick &&
          event.target === event.currentTarget
        ) {
          onClose();
        }
      }}
    >
      <div
        className={["modal-panel", panelClassName].filter(Boolean).join(" ")}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <div className="modal-head">
          <h2 className="modal-title" id={titleId}>
            {title}
          </h2>
          {showCloseButton && (
            <IconButton label={t.modal_close} onClick={onClose}>
              <CloseIcon />
            </IconButton>
          )}
        </div>
        {subtitle && <div className="modal-subtitle">{subtitle}</div>}
        <div className="top-bar-accent" />
        <div className="modal-body">{children}</div>
        <div className="modal-footer">{footer}</div>
      </div>
    </div>,
    document.body,
  );
}

/// Labeled range slider with a live value, mirroring egui's Slider.
export function Slider({
  label,
  value,
  min,
  max,
  step,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
}) {
  return (
    <div className="adv-slider">
      <label>{label}</label>
      <input
        type="range"
        min={min}
        max={max}
        step={step ?? 1}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      <span className="adv-slider-val">{value}</span>
    </div>
  );
}

/// Text input for a model folder/file path, with optional suggestion datalist.
export function ModelPathRow({
  label,
  value,
  suggestions,
  listId,
  onChange,
}: {
  label: string;
  value: string;
  suggestions?: string[];
  listId: string;
  onChange: (v: string) => void;
}) {
  return (
    <div className="adv-row">
      <label>{label}</label>
      <input
        className="adv-text"
        type="text"
        value={value}
        list={suggestions && suggestions.length ? listId : undefined}
        onChange={(e) => onChange(e.target.value)}
      />
      {suggestions && suggestions.length > 0 && (
        <datalist id={listId}>
          {suggestions.map((s) => (
            <option key={s} value={s} />
          ))}
        </datalist>
      )}
    </div>
  );
}
