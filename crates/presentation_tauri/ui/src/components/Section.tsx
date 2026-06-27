import type { ReactNode } from "react";

/// Collapsible side-panel section, mirroring egui's CollapsingHeader.
export function Section({
  title,
  open,
  onToggle,
  children,
}: {
  title: string;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  return (
    <div className="section">
      <div
        className={`section-header ${open ? "open" : ""}`}
        onClick={onToggle}
      >
        {title}
      </div>
      {open && <div className="section-body">{children}</div>}
    </div>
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
