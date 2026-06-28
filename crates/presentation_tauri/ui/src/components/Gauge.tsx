/// Labeled metric gauge (bar + value), mirroring egui's metric_gauge.
export function Gauge({
  label,
  fraction,
  value,
  color,
}: {
  label: string;
  fraction: number;
  value: string;
  color?: string;
}) {
  const normalized = Math.max(0, Math.min(1, fraction));
  const pct = Math.round(normalized * 100);
  return (
    <div
      aria-label={`${label}: ${value}`}
      aria-valuemax={100}
      aria-valuemin={0}
      aria-valuenow={pct}
      className="gauge"
      role="meter"
    >
      <span className="g-label">{label}</span>
      <span className="g-bar">
        <span
          className="g-fill"
          style={{ width: `${pct}%`, background: color ?? "var(--mc-action-muted)" }}
        />
      </span>
      <span className="g-val">{value}</span>
    </div>
  );
}
