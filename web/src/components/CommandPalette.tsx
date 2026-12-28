import { useEffect, useMemo, useRef, useState } from "react";
import {
  ALL_NAV_TOOLS,
  STYLEGUIDE_ENTRY,
  type NavToolEntry,
  type ToolRouteId,
} from "./navCatalog";

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  activeRoute: ToolRouteId;
  onSelectRoute: (route: ToolRouteId) => void;
}

const SEARCHABLE_ITEMS: NavToolEntry[] = [...ALL_NAV_TOOLS, STYLEGUIDE_ENTRY];

function CommandPaletteDialog({
  onClose,
  activeRoute,
  onSelectRoute,
}: Omit<CommandPaletteProps, "open">) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const openerRef = useRef<HTMLElement | null>(null);
  const navigatedRef = useRef(false);
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);

  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return SEARCHABLE_ITEMS;
    return SEARCHABLE_ITEMS.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        item.groupLabel.toLowerCase().includes(q) ||
        item.description.toLowerCase().includes(q) ||
        item.code.includes(q) ||
        item.keywords.some((kw) => kw.includes(q))
    );
  }, [query]);

  useEffect(() => {
    setCursor(0);
  }, [query]);

  useEffect(() => {
    openerRef.current = document.activeElement as HTMLElement | null;
    const dialog = dialogRef.current;
    if (dialog && !dialog.open) {
      dialog.showModal();
    }
    const raf = window.requestAnimationFrame(() => {
      inputRef.current?.focus();
    });

    return () => {
      window.cancelAnimationFrame(raf);
      if (dialog?.open) {
        dialog.close();
      }
      if (!navigatedRef.current && openerRef.current) {
        const opener = openerRef.current;
        window.setTimeout(() => opener.focus(), 0);
      }
    };
  }, []);

  function handleSelect(route: ToolRouteId) {
    navigatedRef.current = true;
    onSelectRoute(route);
    onClose();
  }

  return (
    <dialog
      ref={dialogRef}
      aria-label="Jump to any DevBox tool"
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClick={(e) => {
        if (e.target === dialogRef.current) {
          onClose();
        }
      }}
      className="bp-dialog m-auto mt-[8vh] w-[min(92vw,40rem)] max-w-full p-0"
      style={{
        backgroundColor: "var(--surface-card)",
        color: "var(--ink-primary)",
        border: "2px solid var(--border-strong)",
        borderRadius: "var(--radius-surface)",
        boxShadow: "var(--shadow-modal)",
      }}
    >
      <div
        className="flex items-center gap-3 border-b px-4 py-3"
        style={{
          borderColor: "var(--border-subtle)",
          backgroundColor: "var(--surface-elevated)",
        }}
      >
        <span
          className="font-mono text-xs font-bold tracking-[0.06em]"
          style={{ color: "var(--accent-primary)" }}
        >
          JUMP
        </span>
        <input
          ref={inputRef}
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setCursor((c) => (matches.length ? (c + 1) % matches.length : 0));
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setCursor((c) =>
                matches.length ? (c - 1 + matches.length) % matches.length : 0
              );
            } else if (e.key === "Enter" && matches[cursor]) {
              e.preventDefault();
              e.stopPropagation();
              handleSelect(matches[cursor].id);
            }
          }}
          placeholder="Search all 38 tools (regex, vectorize, pdf, jwt, ocr, lan)..."
          aria-label="Filter all DevBox tools"
          className="w-full min-h-[36px] bg-transparent text-sm outline-none"
          style={{ color: "var(--ink-primary)" }}
        />
        <button
          type="button"
          onClick={onClose}
          className="min-h-[36px] shrink-0 border px-2.5 font-mono text-[11px] font-semibold uppercase cursor-pointer"
          style={{
            borderColor: "var(--border-default)",
            color: "var(--ink-secondary)",
            backgroundColor: "var(--surface-card)",
          }}
        >
          ESC
        </button>
      </div>

      <div
        className="bp-scroll max-h-[60vh] overflow-y-auto divide-y"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        {matches.length === 0 ? (
          <div className="p-6 text-center">
            <p className="text-sm font-medium" style={{ color: "var(--ink-primary)" }}>
              No tools match "{query}"
            </p>
            <p className="mt-1 text-xs" style={{ color: "var(--ink-secondary)" }}>
              Try keywords like regex, pdf, svg, jwt, ffmpeg, ocr, or ports.
            </p>
          </div>
        ) : (
          matches.map((item, idx) => {
            const focused = idx === cursor;
            const current = item.id === activeRoute;
            return (
              <button
                key={item.id}
                type="button"
                onMouseEnter={() => setCursor(idx)}
                onClick={() => handleSelect(item.id)}
                className="flex w-full min-h-[48px] items-center justify-between gap-3 px-4 py-2.5 text-left transition-colors cursor-pointer"
                style={{
                  backgroundColor: focused
                    ? "var(--surface-muted)"
                    : "var(--surface-card)",
                  borderLeft: focused
                    ? "3px solid var(--accent-primary)"
                    : "3px solid transparent",
                }}
              >
                <div className="min-w-0">
                  <div className="flex items-baseline gap-2.5">
                    <span
                      className="font-mono text-xs font-semibold tabular-nums"
                      style={{
                        color: current
                          ? "var(--accent-primary)"
                          : "var(--ink-muted)",
                      }}
                    >
                      {item.code}
                    </span>
                    <span
                      className="text-sm font-semibold"
                      style={{
                        color: current
                          ? "var(--accent-primary)"
                          : "var(--ink-primary)",
                      }}
                    >
                      {item.label}
                    </span>
                    <span
                      className="font-mono text-[11px] uppercase"
                      style={{ color: "var(--ink-muted)" }}
                    >
                      {item.groupLabel}
                    </span>
                  </div>
                  <p
                    className="mt-0.5 truncate text-xs"
                    style={{ color: "var(--ink-secondary)" }}
                  >
                    {item.description}
                  </p>
                </div>
                {current && (
                  <span
                    className="shrink-0 font-mono text-[11px] font-semibold uppercase"
                    style={{ color: "var(--accent-primary)" }}
                  >
                    [ACTIVE]
                  </span>
                )}
              </button>
            );
          })
        )}
      </div>

      <div
        className="flex flex-wrap items-center justify-between gap-2 border-t px-4 py-2 font-mono text-[11px]"
        style={{
          borderColor: "var(--border-subtle)",
          backgroundColor: "var(--surface-elevated)",
          color: "var(--ink-muted)",
        }}
      >
        <span>Up/Down to move, Enter to open directly</span>
        <span>{matches.length} direct tools</span>
      </div>
    </dialog>
  );
}

export function CommandPalette({
  open,
  onClose,
  activeRoute,
  onSelectRoute,
}: CommandPaletteProps) {
  if (!open) return null;
  return (
    <CommandPaletteDialog
      onClose={onClose}
      activeRoute={activeRoute}
      onSelectRoute={onSelectRoute}
    />
  );
}
