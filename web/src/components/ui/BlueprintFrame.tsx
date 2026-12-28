import type { ReactNode } from "react";

interface BlueprintFrameProps {
  index?: string;
  title?: string;
  specTag?: string;
  headerRight?: ReactNode;
  crosshairs?: boolean;
  emphasis?: "default" | "strong" | "muted";
  className?: string;
  bodyClassName?: string;
  children: ReactNode;
}

function CornerCrosshair({ position }: { position: "tl" | "tr" | "bl" | "br" }) {
  const posClass =
    position === "tl"
      ? "-top-[6px] -left-[6px]"
      : position === "tr"
        ? "-top-[6px] -right-[6px]"
        : position === "bl"
          ? "-bottom-[6px] -left-[6px]"
          : "-bottom-[6px] -right-[6px]";

  return (
    <svg
      aria-hidden="true"
      width="11"
      height="11"
      viewBox="0 0 11 11"
      className={`pointer-events-none absolute ${posClass}`}
      style={{ color: "var(--border-strong)" }}
    >
      <path
        d="M5.5 0V11M0 5.5H11"
        stroke="currentColor"
        strokeWidth="1"
        shapeRendering="crispEdges"
      />
    </svg>
  );
}

export function BlueprintFrame({
  index,
  title,
  specTag,
  headerRight,
  crosshairs = false,
  emphasis = "default",
  className = "",
  bodyClassName = "p-4 sm:p-5",
  children,
}: BlueprintFrameProps) {
  const bg =
    emphasis === "muted" ? "var(--surface-muted)" : "var(--surface-card)";
  const border =
    emphasis === "strong" ? "var(--border-default)" : "var(--border-subtle)";
  const borderWidth = "1px";

  return (
    <section
      className={`relative ${className}`}
      style={{
        backgroundColor: bg,
        borderColor: border,
        borderWidth,
        borderStyle: "solid",
        borderRadius: "var(--radius-surface)",
      }}
    >
      {crosshairs && (
        <>
          <CornerCrosshair position="tl" />
          <CornerCrosshair position="tr" />
          <CornerCrosshair position="bl" />
          <CornerCrosshair position="br" />
        </>
      )}

      {(index || title || specTag || headerRight) && (
        <header
          className="flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2.5 sm:px-5"
          style={{
            borderColor: "var(--border-subtle)",
            backgroundColor: "var(--surface-elevated)",
          }}
        >
          <div className="flex min-w-0 flex-wrap items-baseline gap-2.5">
            {index && (
              <span
                className="font-mono text-xs font-semibold tracking-[0.06em] tabular-nums"
                style={{ color: "var(--accent-primary)" }}
              >
                {index}
              </span>
            )}
            {title && (
              <h2
                className="text-sm font-semibold tracking-[-0.01em] uppercase sm:text-[15px]"
                style={{ color: "var(--ink-primary)" }}
              >
                {title}
              </h2>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {specTag && <BracketTag>{specTag}</BracketTag>}
            {headerRight}
          </div>
        </header>
      )}

      <div className={bodyClassName}>{children}</div>
    </section>
  );
}

interface BracketTagProps {
  children: ReactNode;
  tone?: "muted" | "primary" | "accent" | "success" | "warning" | "danger";
  className?: string;
}

export function BracketTag({
  children,
  tone = "muted",
  className = "",
}: BracketTagProps) {
  const colorMap: Record<NonNullable<BracketTagProps["tone"]>, string> = {
    muted: "var(--ink-secondary)",
    primary: "var(--ink-primary)",
    accent: "var(--accent-primary)",
    success: "var(--status-success)",
    warning: "var(--status-warning)",
    danger: "var(--status-danger)",
  };

  return (
    <span
      className={`inline-flex items-center font-mono text-xs font-medium tracking-[0.06em] uppercase tabular-nums ${className}`}
      style={{ color: colorMap[tone] }}
    >
      [ {children} ]
    </span>
  );
}

interface SpecStampProps {
  children: ReactNode;
  tone?: "accent" | "primary" | "success" | "warning" | "danger";
  pill?: boolean;
  className?: string;
}

export function SpecStamp({
  children,
  tone = "primary",
  pill = false,
  className = "",
}: SpecStampProps) {
  const colorMap: Record<NonNullable<SpecStampProps["tone"]>, string> = {
    accent: "var(--accent-primary)",
    primary: "var(--ink-primary)",
    success: "var(--status-success)",
    warning: "var(--status-warning)",
    danger: "var(--status-danger)",
  };

  return (
    <span
      className={`inline-flex items-center border px-2.5 py-0.5 font-mono text-xs font-semibold tracking-[0.06em] uppercase tabular-nums ${className}`}
      style={{
        borderColor: colorMap[tone],
        color: colorMap[tone],
        backgroundColor: "var(--surface-card)",
        borderRadius: pill ? "var(--radius-stamp)" : "var(--radius-badge)",
      }}
    >
      {children}
    </span>
  );
}

export interface TitleBlockCell {
  label: string;
  value: ReactNode;
  span?: 1 | 2;
}

interface TitleBlockTableProps {
  cells: TitleBlockCell[];
  className?: string;
}

export function TitleBlockTable({ cells, className = "" }: TitleBlockTableProps) {
  return (
    <dl
      className={`grid grid-cols-1 border-t border-l sm:grid-cols-2 ${className}`}
      style={{
        borderColor: "var(--border-subtle)",
        backgroundColor: "var(--surface-card)",
      }}
    >
      {cells.map((cell) => (
        <div
          key={cell.label}
          className={`border-r border-b px-3.5 py-2.5 ${
            cell.span === 2 ? "sm:col-span-2" : ""
          }`}
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <dt
            className="font-mono text-[11px] font-medium tracking-[0.06em] uppercase"
            style={{ color: "var(--ink-muted)" }}
          >
            {cell.label}
          </dt>
          <dd
            className="mt-0.5 font-mono text-sm font-semibold tabular-nums"
            style={{ color: "var(--ink-primary)" }}
          >
            {cell.value}
          </dd>
        </div>
      ))}
    </dl>
  );
}

interface RulerDividerProps {
  index?: string;
  label: string;
  meta?: string;
  className?: string;
}

export function RulerDivider({
  index,
  label,
  meta,
  className = "",
}: RulerDividerProps) {
  return (
    <div className={`space-y-1.5 ${className}`}>
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <div className="flex items-baseline gap-2.5">
          {index && (
            <span
              className="font-mono text-xs font-bold tracking-[0.08em] tabular-nums"
              style={{ color: "var(--accent-primary)" }}
            >
              {index}
            </span>
          )}
          <span
            className="font-mono text-xs font-semibold tracking-[0.08em] uppercase"
            style={{ color: "var(--ink-primary)" }}
          >
            {label}
          </span>
        </div>
        {meta && <BracketTag tone="muted">{meta}</BracketTag>}
      </div>
      <div
        className="bp-ruler-ticks border-b"
        style={{ borderColor: "var(--border-default)" }}
        aria-hidden="true"
      />
    </div>
  );
}
