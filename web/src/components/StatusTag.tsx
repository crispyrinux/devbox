interface StatusTagProps {
  tone: "ok" | "err" | "neutral" | "accent";
  label: string;
}

export function StatusTag({ tone, label }: StatusTagProps) {
  const colorMap: Record<StatusTagProps["tone"], string> = {
    ok: "var(--status-ok)",
    err: "var(--status-err)",
    neutral: "var(--text-secondary)",
    accent: "var(--accent-primary)",
  };

  return (
    <span
      className="inline-flex items-center rounded-[2px] border px-2 py-0.5 font-mono text-xs font-medium"
      style={{
        borderColor: colorMap[tone],
        color: colorMap[tone],
        backgroundColor: "var(--bg-elevated)",
      }}
    >
      {label}
    </span>
  );
}
