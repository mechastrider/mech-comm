import type { ReactNode } from "react";

/// Collapsible side-panel section, mirroring egui's CollapsingHeader.
/// `id` keeps the DOM id stable across languages (localized titles may not
/// slugify to a usable ASCII id).
export function Section({
  id,
  title,
  open,
  onToggle,
  children,
  dataTour,
}: {
  id?: string;
  title: string;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
  dataTour?: string;
}) {
  const bodyId = `section-${id ?? title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
  return (
    <section className="section" data-tour={dataTour}>
      <button
        aria-controls={bodyId}
        aria-expanded={open}
        className={`section-header ${open ? "open" : ""}`}
        type="button"
        onClick={onToggle}
      >
        {title}
      </button>
      {open && <div className="section-body" id={bodyId}>{children}</div>}
    </section>
  );
}

/// Label/value read-only row inside a section.
export function Row({
  label,
  value,
  warn,
}: {
  label: string;
  value: string;
  warn?: boolean;
}) {
  return (
    <div className="row">
      <span>{label}</span>
      <span className="val" style={warn ? { color: "var(--yellow-bright)" } : undefined}>
        {value}
      </span>
    </div>
  );
}
