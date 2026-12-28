interface StatusTagProps {
  tone: "ok" | "err" | "neutral" | "accent" | "warn";
  label: string;
}

export function StatusTag({ tone, label }: StatusTagProps) {
  const colorMap: Record<StatusTagProps["tone"], string> = {
    ok: "var(--status-success)",
    err: "var(--status-danger)",
    warn: "var(--status-warning)",
    neutral: "var(--ink-secondary)",
    accent: "var(--accent-primary)",
  };

  return (
    <span
      className="inline-flex items-center border px-2 py-0.5 font-mono text-xs font-semibold tracking-[0.04em] tabular-nums"
      style={{
        borderColor: colorMap[tone],
        color: colorMap[tone],
        backgroundColor: "var(--surface-card)",
        borderRadius: "var(--radius-badge)",
      }}
    >
      {label}
    </span>
  );
}
