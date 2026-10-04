import {
  useEffect,
  useId,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";

import { useI18n } from "../i18n";
import { CloseIcon, IconButton } from "./IconButton";

const CUSTOM_PATH_VALUE = "__custom__";

function normalizeModelPath(path: string): string {
  return path.replace(/\\/g, "/").replace(/\/+$/, "");
}

function stepNumberInput(input: HTMLInputElement, deltaY: number) {
  const step = input.step ? parseFloat(input.step) : 1;
  const min = input.min !== "" ? parseFloat(input.min) : Number.NEGATIVE_INFINITY;
  const max = input.max !== "" ? parseFloat(input.max) : Number.POSITIVE_INFINITY;
  const parsed = input.value === "" ? 0 : parseFloat(input.value);
  if (!Number.isFinite(parsed) || !Number.isFinite(step)) return;

  let next = parsed + (deltaY < 0 ? step : -step);
  next = Math.min(max, Math.max(min, next));

  if (Number.isInteger(step)) {
    next = Math.round(next);
  } else {
    const decimals = step.toString().split(".")[1]?.length ?? 0;
    next = Number(next.toFixed(decimals));
  }

  const valueSetter = Object.getOwnPropertyDescriptor(
    HTMLInputElement.prototype,
    "value",
  )?.set;
  if (valueSetter) {
    valueSetter.call(input, String(next));
  } else {
    input.value = String(next);
  }
  input.dispatchEvent(new Event("input", { bubbles: true }));
  input.dispatchEvent(new Event("change", { bubbles: true }));
}

/// WebView2 scroll-chains wheel on number inputs into `.modal-body`. Block the
/// default (scroll) but apply the delta to the field ourselves so React sees it.
function useNumberInputWheelInModal(containerRef: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const cleanups = new Map<HTMLInputElement, () => void>();

    const attach = (input: HTMLInputElement) => {
      if (cleanups.has(input)) return;

      const onWheel = (event: WheelEvent) => {
        if (event.deltaY === 0) return;
        event.preventDefault();
        event.stopPropagation();
        stepNumberInput(input, event.deltaY);
      };
      input.addEventListener("wheel", onWheel, { passive: false });
      cleanups.set(input, () => input.removeEventListener("wheel", onWheel));
    };

    const detach = (input: HTMLInputElement) => {
      cleanups.get(input)?.();
      cleanups.delete(input);
    };

    const onFocusIn = (event: FocusEvent) => {
      const target = event.target;
      if (target instanceof HTMLInputElement && target.type === "number" && el.contains(target)) {
        attach(target);
      }
    };

    const onFocusOut = (event: FocusEvent) => {
      const target = event.target;
      if (!(target instanceof HTMLInputElement) || target.type !== "number") return;
      queueMicrotask(() => {
        const active = document.activeElement;
        if (active instanceof HTMLInputElement && active.type === "number" && el.contains(active)) {
          return;
        }
        detach(target);
      });
    };

    el.addEventListener("focusin", onFocusIn, true);
    el.addEventListener("focusout", onFocusOut, true);
    return () => {
      el.removeEventListener("focusin", onFocusIn, true);
      el.removeEventListener("focusout", onFocusOut, true);
      for (const cleanup of cleanups.values()) cleanup();
      cleanups.clear();
    };
  }, []);
}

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
  initialFocusRef?: RefObject<HTMLElement | null>;
  panelClassName?: string;
  closeOnOverlayClick?: boolean;
  closeOnEscape?: boolean;
  showCloseButton?: boolean;
}) {
  const { t } = useI18n();
  const titleId = useId();
  const bodyRef = useRef<HTMLDivElement>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  useNumberInputWheelInModal(bodyRef);

  useEffect(() => {
    initialFocusRef?.current?.focus();
    const previouslyFocused = document.activeElement as HTMLElement | null;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && closeOnEscape) {
        event.preventDefault();
        onCloseRef.current();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      previouslyFocused?.focus?.();
    };
    // onClose is read via ref so parent re-renders (poll loop) do not re-run
    // this effect and steal focus from inputs inside the modal.
  }, [initialFocusRef, closeOnEscape]);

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
        <div className="modal-body" ref={bodyRef}>
          {children}
        </div>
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

/// Model folder path: native select from scanned suggestions, or custom text path.
export function ModelPathRow({
  label,
  value,
  suggestions,
  listId: _listId,
  onChange,
}: {
  label: string;
  value: string;
  suggestions?: string[];
  listId: string;
  onChange: (v: string) => void;
}) {
  const { t } = useI18n();
  const paths = suggestions ?? [];
  const normalizedValue = normalizeModelPath(value);
  const valueInList = paths.some(
    (path) => normalizeModelPath(path) === normalizedValue,
  );
  const [customMode, setCustomMode] = useState(
    () => paths.length === 0 || (value !== "" && !valueInList),
  );

  useEffect(() => {
    if (paths.length > 0 && valueInList) {
      setCustomMode(false);
    }
  }, [paths.length, valueInList]);

  if (!customMode && paths.length > 0) {
    const selectValue = valueInList ? value : paths[0] ?? "";
    return (
      <div className="adv-row">
        <label>{label}</label>
        <select
          className="selector"
          value={selectValue}
          onChange={(event) => {
            const next = event.target.value;
            if (next === CUSTOM_PATH_VALUE) {
              setCustomMode(true);
              return;
            }
            onChange(next);
          }}
        >
          {paths.map((path) => (
            <option key={path} value={path}>
              {path}
            </option>
          ))}
          <option value={CUSTOM_PATH_VALUE}>{t.model_path_custom}</option>
        </select>
      </div>
    );
  }

  return (
    <div className="adv-row model-path-row">
      <label>{label}</label>
      <div className="model-path-row-controls">
        <input
          className="adv-text"
          type="text"
          value={value}
          onChange={(event) => onChange(event.target.value)}
        />
        {paths.length > 0 && (
          <button
            className="btn-physical model-path-pick-btn"
            type="button"
            onClick={() => setCustomMode(false)}
          >
            {t.model_path_from_list}
          </button>
        )}
      </div>
    </div>
  );
}
