interface SegmentedScaleBarProps {
  label: string;
  value: number;
  max?: number;
  detail?: string;
}

export function SegmentedScaleBar({
  label,
  value,
  max = 100,
  detail,
}: SegmentedScaleBarProps) {
  const safeMax = max <= 0 ? 100 : max;
  const clamped = Math.max(0, Math.min(safeMax, value));
  const pct = Math.round((clamped / safeMax) * 100);

  return (
    <div className="space-y-1.5">
      <div className="flex flex-wrap items-baseline justify-between gap-2 font-mono text-xs">
        <span
          className="font-semibold tracking-[0.05em] uppercase"
          style={{ color: "var(--ink-primary)" }}
        >
          {label}
        </span>
        <span
          className="tabular-nums"
          style={{ color: "var(--ink-secondary)" }}
        >
          {detail ? `${detail} / ${pct}%` : `${pct}%`}
        </span>
      </div>

      <div
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={safeMax}
        aria-valuenow={clamped}
        className="h-4 w-full border p-0.5"
        style={{
          borderColor: "var(--border-default)",
          backgroundColor: "var(--surface-elevated)",
          borderRadius: "var(--radius-control)",
        }}
      >
        <div
          className="bp-segmented-fill h-full transition-[width] duration-150"
          style={{ width: `${pct}%` }}
        />
      </div>
    </div>
  );
}
