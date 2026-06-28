import type { Light } from "../types";

/// Cockpit indicator: a glowing lamp plus an uppercase label, matching egui's
/// `cockpit_indicator`.
export function Indicator({
  light,
  label,
  title,
}: {
  light: Light;
  label: string;
  title?: string;
}) {
  return (
    <div className="indicator" aria-label={`${label}: ${light}`} title={title}>
      <span aria-hidden="true" className={`light light-${light}`} />
      <span>{label}</span>
    </div>
  );
}
