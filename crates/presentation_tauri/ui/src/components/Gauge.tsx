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
  const pct = Math.round(Math.max(0, Math.min(1, fraction)) * 100);
  return (
    <div className="gauge">
      <span className="g-label">{label}</span>
      <span className="g-bar">
        <span
          className="g-fill"
          style={{ width: `${pct}%`, background: color ?? "var(--amber-dim)" }}
        />
      </span>
      <span className="g-val">{value}</span>
    </div>
  );
}
