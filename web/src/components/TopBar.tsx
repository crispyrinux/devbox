import { useMemo, useState } from "react";
import type { Theme } from "../hooks/useTheme";

export type ActiveView =
  | "inbox"
  | "crypto"
  | "auth"
  | "qr"
  | "text"
  | "images"
  | "media"
  | "docs"
  | "files"
  | "specialist"
  | "network"
  | "jobs"
  | "logs"
  | "ai"
  | "system";

interface TopBarProps {
  activeView: ActiveView;
  onSelectView: (view: ActiveView) => void;
  theme: Theme;
  onToggleTheme: () => void;
}

const NAV_STORAGE_KEY = "devbox.navOrder.v1";

const DEFAULT_NAV_ITEMS: Array<{ id: ActiveView; label: string }> = [
  { id: "inbox", label: "Discovery Inbox" },
  { id: "crypto", label: "Hash & Encoding" },
  { id: "auth", label: "Auth Tools" },
  { id: "qr", label: "QR Tools" },
  { id: "text", label: "Formatters" },
  { id: "images", label: "Images" },
  { id: "media", label: "Media" },
  { id: "docs", label: "Docs" },
  { id: "files", label: "Files" },
  { id: "specialist", label: "Specialist" },
  { id: "network", label: "Network" },
  { id: "jobs", label: "Jobs" },
  { id: "logs", label: "Logs" },
  { id: "ai", label: "AI Settings" },
  { id: "system", label: "System & Tools" },
];

const DEFAULT_ORDER: ActiveView[] = DEFAULT_NAV_ITEMS.map((item) => item.id);

function loadNavOrder(): ActiveView[] {
  if (typeof window === "undefined") return DEFAULT_ORDER;
  try {
    const raw = window.localStorage.getItem(NAV_STORAGE_KEY);
    if (!raw) return DEFAULT_ORDER;
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return DEFAULT_ORDER;
    const validSet = new Set<ActiveView>(DEFAULT_ORDER);
    const cleaned: ActiveView[] = [];
    for (const entry of parsed) {
      if (
        typeof entry === "string" &&
        validSet.has(entry as ActiveView) &&
        !cleaned.includes(entry as ActiveView)
      ) {
        cleaned.push(entry as ActiveView);
      }
    }
    for (const id of DEFAULT_ORDER) {
      if (!cleaned.includes(id)) cleaned.push(id);
    }
    return cleaned;
  } catch {
    return DEFAULT_ORDER;
  }
}

export function TopBar({
  activeView,
  onSelectView,
  theme,
  onToggleTheme,
}: TopBarProps) {
  const [navOrder, setNavOrder] = useState<ActiveView[]>(loadNavOrder);
  const [draggingId, setDraggingId] = useState<ActiveView | null>(null);
  const [dragOverId, setDragOverId] = useState<ActiveView | null>(null);

  const labelById = useMemo(() => {
    const map = new Map<ActiveView, string>();
    for (const item of DEFAULT_NAV_ITEMS) {
      map.set(item.id, item.label);
    }
    return map;
  }, []);

  const isCustomOrder = useMemo(
    () => navOrder.some((id, idx) => id !== DEFAULT_ORDER[idx]),
    [navOrder]
  );

  function persistOrder(next: ActiveView[]) {
    setNavOrder(next);
    try {
      window.localStorage.setItem(NAV_STORAGE_KEY, JSON.stringify(next));
    } catch {
      // Ignore storage failures in restricted contexts
    }
  }

  function handleDropOn(targetId: ActiveView) {
    if (!draggingId || draggingId === targetId) {
      setDraggingId(null);
      setDragOverId(null);
      return;
    }
    const next = [...navOrder];
    const fromIdx = next.indexOf(draggingId);
    const toIdx = next.indexOf(targetId);
    if (fromIdx === -1 || toIdx === -1) {
      setDraggingId(null);
      setDragOverId(null);
      return;
    }
    const [moved] = next.splice(fromIdx, 1);
    next.splice(toIdx, 0, moved);
    persistOrder(next);
    setDraggingId(null);
    setDragOverId(null);
  }

  function handleResetOrder() {
    persistOrder(DEFAULT_ORDER);
  }

  return (
    <header
      className="border-b"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
        <div className="flex flex-wrap items-center gap-4">
          <div className="flex items-baseline gap-2.5">
            <span className="font-mono text-base font-semibold tracking-tight">
              DEVBOX
            </span>
            <span
              className="font-mono text-xs tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              127.0.0.1
            </span>
          </div>

          <nav
            aria-label="Primary sections (drag to reorder)"
            className="flex flex-wrap items-center gap-2"
          >
            {navOrder.map((id) => {
              const label = labelById.get(id) ?? id;
              const active = activeView === id;
              const isDropTarget = dragOverId === id && draggingId !== id;
              const isDragging = draggingId === id;
              return (
                <button
                  key={id}
                  type="button"
                  draggable
                  onDragStart={(e) => {
                    setDraggingId(id);
                    e.dataTransfer.effectAllowed = "move";
                    e.dataTransfer.setData("text/plain", id);
                  }}
                  onDragOver={(e) => {
                    e.preventDefault();
                    e.dataTransfer.dropEffect = "move";
                    if (dragOverId !== id) setDragOverId(id);
                  }}
                  onDragLeave={() => {
                    if (dragOverId === id) setDragOverId(null);
                  }}
                  onDrop={(e) => {
                    e.preventDefault();
                    handleDropOn(id);
                  }}
                  onDragEnd={() => {
                    setDraggingId(null);
                    setDragOverId(null);
                  }}
                  onClick={() => onSelectView(id)}
                  aria-current={active ? "page" : undefined}
                  title="Click to open, drag to reorder"
                  className="min-h-[44px] rounded-[4px] border px-3 py-2 text-sm font-medium transition-[border-color,opacity] cursor-grab active:cursor-grabbing"
                  style={
                    active
                      ? {
                          backgroundColor: "var(--accent-primary)",
                          borderColor: isDropTarget
                            ? "var(--text-primary)"
                            : "var(--accent-primary)",
                          color: "var(--accent-ink)",
                          opacity: isDragging ? 0.5 : 1,
                          outline: isDropTarget
                            ? "2px dashed var(--text-primary)"
                            : undefined,
                        }
                      : {
                          backgroundColor: "var(--bg-elevated)",
                          borderColor: isDropTarget
                            ? "var(--accent-primary)"
                            : "var(--border-default)",
                          color: "var(--text-primary)",
                          opacity: isDragging ? 0.5 : 1,
                          outline: isDropTarget
                            ? "2px dashed var(--accent-primary)"
                            : undefined,
                        }
                  }
                >
                  {label}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {isCustomOrder && (
            <button
              type="button"
              onClick={handleResetOrder}
              className="wb-btn-secondary font-mono text-xs min-h-[44px]"
              title="Restore default navigation tab order"
            >
              Reset Tabs
            </button>
          )}
          <button
            type="button"
            onClick={onToggleTheme}
            aria-pressed={theme === "dark"}
            aria-label={`Switch to ${theme === "light" ? "dark" : "light"} theme`}
            className="wb-btn-secondary font-mono text-xs min-h-[44px]"
          >
            Theme: {theme === "light" ? "Light" : "Dark"}
          </button>
        </div>
      </div>
    </header>
  );
}
