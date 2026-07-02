import {
  useEffect,
  useId,
  useRef,
  type ReactNode,
  type RefObject,
} from "react";

import { useI18n } from "../i18n";

/// Modal shell: dimmed overlay, bordered panel, header with a CLOSE button.
/// Mirrors egui's `Modal` + `modal_header`.
export function Modal({
  title,
  subtitle,
  onClose,
  children,
  footer,
  initialFocusRef,
}: {
  title: string;
  subtitle?: string;
  onClose: () => void;
  children: ReactNode;
  footer: ReactNode;
  initialFocusRef?: RefObject<HTMLElement>;
}) {
  const { t } = useI18n();
  const dialogRef = useRef<HTMLDialogElement>(null);
  const titleId = useId();

  useEffect(() => {
    const dialog = dialogRef.current;
    if (dialog && !dialog.open) {
      dialog.showModal();
      initialFocusRef?.current?.focus();
    }
    return () => {
      if (dialog?.open) dialog.close();
    };
  }, [initialFocusRef]);

  return (
    <dialog
      aria-labelledby={titleId}
      className="modal-overlay"
      ref={dialogRef}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div className="modal-panel">
        <div className="modal-head">
          <h2 className="modal-title" id={titleId}>{title}</h2>
          <button className="btn-physical" type="button" onClick={onClose}>
            {t.modal_close}
          </button>
        </div>
        {subtitle && <div className="modal-subtitle">{subtitle}</div>}
        <div className="top-bar-accent" />
        <div className="modal-body">{children}</div>
        <div className="modal-footer">{footer}</div>
      </div>
    </dialog>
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
