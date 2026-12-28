import type { ReactNode } from "react";
import { SpecStamp } from "./BlueprintFrame";

export type StatePlateVariant = "empty" | "loading" | "error";

interface StatePlateProps {
  variant: StatePlateVariant;
  title: string;
  description: string;
  action?: ReactNode;
}

export function StatePlate({
  variant,
  title,
  description,
  action,
}: StatePlateProps) {
  const stampText =
    variant === "loading"
      ? "RUNNING"
      : variant === "error"
        ? "ERR"
        : "EMPTY";
  const stampTone =
    variant === "loading"
      ? "accent"
      : variant === "error"
        ? "danger"
        : "primary";

  return (
    <div
      role={variant === "error" ? "alert" : "status"}
      className="flex flex-col items-start justify-between gap-3 border p-4 sm:flex-row sm:items-center"
      style={{
        borderColor:
          variant === "error"
            ? "var(--status-danger)"
            : "var(--border-default)",
        borderStyle: variant === "empty" ? "dashed" : "solid",
        backgroundColor: "var(--surface-elevated)",
        borderRadius: "var(--radius-surface)",
      }}
    >
      <div className="space-y-1">
        <div className="flex flex-wrap items-center gap-2">
          <SpecStamp tone={stampTone}>{stampText}</SpecStamp>
          <p
            className="text-sm font-semibold"
            style={{ color: "var(--ink-primary)" }}
          >
            {title}
          </p>
        </div>
        <p
          className="max-w-[65ch] text-sm"
          style={{ color: "var(--ink-secondary)" }}
        >
          {description}
        </p>
      </div>
      {action && <div className="shrink-0">{action}</div>}
    </div>
  );
}
