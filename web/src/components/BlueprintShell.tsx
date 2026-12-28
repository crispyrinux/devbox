import { useEffect, useMemo, useState, type ReactNode } from "react";
import type { Theme } from "../hooks/useTheme";
import { CommandPalette } from "./CommandPalette";
import {
  ALL_NAV_TOOLS,
  findNavEntry,
  NAV_GROUPS,
  type ToolRouteId,
} from "./navCatalog";

interface BlueprintShellProps {
  activeRoute: ToolRouteId;
  onSelectRoute: (route: ToolRouteId) => void;
  theme: Theme;
  onToggleTheme: () => void;
  children: ReactNode;
}

const PINS_STORAGE_KEY = "devbox.pinnedTools.v1";

function loadPinnedRoutes(): ToolRouteId[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(PINS_STORAGE_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const valid = new Set<string>(ALL_NAV_TOOLS.map((t) => t.id));
    return parsed.filter(
      (entry): entry is ToolRouteId =>
        typeof entry === "string" && valid.has(entry)
    );
  } catch {
    return [];
  }
}

function BlueprintBrandMark() {
  return (
    <svg
      aria-hidden="true"
      width="20"
      height="20"
      viewBox="0 0 20 20"
      fill="none"
      className="shrink-0"
      style={{ color: "var(--accent-primary)" }}
    >
      <rect
        x="1"
        y="1"
        width="18"
        height="18"
        stroke="currentColor"
        strokeWidth="1.5"
      />
      <path
        d="M1 1L19 19M19 1L1 19"
        stroke="currentColor"
        strokeWidth="1"
        strokeOpacity="0.55"
      />
      <rect x="7" y="7" width="6" height="6" fill="currentColor" />
    </svg>
  );
}

export function BlueprintShell({
  activeRoute,
  onSelectRoute,
  theme,
  onToggleTheme,
  children,
}: BlueprintShellProps) {
  const activeEntry = findNavEntry(activeRoute);

  const [mobileNavOpen, setMobileNavOpen] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [sidebarFilter, setSidebarFilter] = useState("");
  const [pinnedIds, setPinnedIds] = useState<ToolRouteId[]>(loadPinnedRoutes);
  const [openGroupId, setOpenGroupId] = useState<string | null>(
    activeEntry.groupId !== "design" ? activeEntry.groupId : "workflow"
  );

  // Keep only the active tool's domain open when navigating via Ctrl+K or hash link
  useEffect(() => {
    if (activeEntry.groupId !== "design") {
      setOpenGroupId(activeEntry.groupId);
    }
  }, [activeEntry.groupId]);

  // Global Ctrl+K / Cmd+K quick jumper
  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (e.key === "Escape" && mobileNavOpen) {
        setMobileNavOpen(false);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mobileNavOpen]);

  const isPinned = pinnedIds.includes(activeRoute);

  function togglePin(route: ToolRouteId) {
    if (route === "styleguide") return;
    setPinnedIds((prev) => {
      const exists = prev.includes(route);
      const next = exists
        ? prev.filter((id) => id !== route)
        : [route, ...prev].slice(0, 6);
      try {
        window.localStorage.setItem(PINS_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // Ignore storage errors
      }
      return next;
    });
  }

  function toggleGroup(groupId: string) {
    setOpenGroupId((prev) => (prev === groupId ? null : groupId));
  }

  function handleNavigate(route: ToolRouteId) {
    onSelectRoute(route);
    setMobileNavOpen(false);
  }

  const filterTerm = sidebarFilter.trim().toLowerCase();

  const filteredFlatMatches = useMemo(() => {
    if (!filterTerm) return [];
    return ALL_NAV_TOOLS.filter(
      (item) =>
        item.label.toLowerCase().includes(filterTerm) ||
        item.groupLabel.toLowerCase().includes(filterTerm) ||
        item.code.includes(filterTerm) ||
        item.keywords.some((kw) => kw.includes(filterTerm))
    );
  }, [filterTerm]);

  const pinnedEntries = useMemo(
    () =>
      pinnedIds
        .map((id) => ALL_NAV_TOOLS.find((t) => t.id === id))
        .filter((item): item is NonNullable<typeof item> => Boolean(item)),
    [pinnedIds]
  );

  function renderToolButton(item: (typeof ALL_NAV_TOOLS)[number]) {
    const active = activeRoute === item.id;
    return (
      <button
        key={item.id}
        type="button"
        onClick={() => handleNavigate(item.id)}
        aria-current={active ? "page" : undefined}
        className="bp-rail-link flex min-h-[44px] w-full items-center gap-2.5 px-2.5 py-2 text-left text-sm transition-colors cursor-pointer lg:min-h-[34px] lg:py-1.5"
        style={{
          backgroundColor: active ? "var(--surface-muted)" : "transparent",
          color: active ? "var(--accent-primary)" : "var(--ink-primary)",
          fontWeight: active ? 600 : 400,
          borderLeft: active
            ? "2px solid var(--accent-primary)"
            : "2px solid transparent",
        }}
      >
        <span
          className="w-7 shrink-0 font-mono text-[11px] tabular-nums"
          style={{
            color: active ? "var(--accent-primary)" : "var(--ink-muted)",
          }}
        >
          {item.code}
        </span>
        <span className="truncate">{item.label}</span>
      </button>
    );
  }

  function renderRailContent() {
    return (
      <div className="flex h-full flex-col">
        {/* Brand Plate */}
        <div
          className="flex items-center justify-between gap-2 border-b px-4 py-3"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <button
            type="button"
            onClick={() => handleNavigate("inbox")}
            className="flex min-h-[44px] items-center gap-2.5 text-left cursor-pointer"
          >
            <BlueprintBrandMark />
            <div className="leading-tight">
              <div
                className="text-sm font-bold tracking-[0.04em] uppercase"
                style={{ color: "var(--ink-primary)" }}
              >
                DEVBOX
              </div>
              <div
                className="font-mono text-[11px] tabular-nums"
                style={{ color: "var(--ink-muted)" }}
              >
                127.0.0.1 // 38 TOOLS
              </div>
            </div>
          </button>

          {mobileNavOpen && (
            <button
              type="button"
              onClick={() => setMobileNavOpen(false)}
              className="min-h-[44px] border px-3 font-mono text-xs font-semibold uppercase cursor-pointer lg:hidden"
              style={{
                borderColor: "var(--border-default)",
                color: "var(--ink-primary)",
                backgroundColor: "var(--surface-elevated)",
              }}
            >
              Close
            </button>
          )}
        </div>

        {/* Instant Tool Filter */}
        <div
          className="border-b px-3.5 py-2.5"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <label htmlFor="rail-tool-filter" className="sr-only">
            Filter all 38 tools
          </label>
          <input
            id="rail-tool-filter"
            type="search"
            value={sidebarFilter}
            onChange={(e) => setSidebarFilter(e.target.value)}
            placeholder="Filter 38 tools..."
            className="w-full min-h-[38px] border px-3 py-1.5 text-sm transition-colors"
            style={{
              backgroundColor: "var(--surface-elevated)",
              borderColor: "var(--border-subtle)",
              color: "var(--ink-primary)",
              borderRadius: "var(--radius-control)",
            }}
          />
        </div>

        {/* Precision Index Navigation */}
        <nav
          aria-label="Direct DevBox tool index"
          className="bp-scroll flex-1 overflow-y-auto px-2.5 py-3 space-y-3"
        >
          {filterTerm ? (
            <div className="space-y-1">
              <div
                className="px-2.5 pb-1 font-mono text-[10px] font-semibold tracking-[0.08em] uppercase"
                style={{ color: "var(--ink-muted)" }}
              >
                Matches ({filteredFlatMatches.length})
              </div>
              {filteredFlatMatches.length === 0 ? (
                <p
                  className="px-2.5 py-2 text-xs"
                  style={{ color: "var(--ink-secondary)" }}
                >
                  No tool matches "{sidebarFilter}".
                </p>
              ) : (
                <ul className="space-y-0.5">
                  {filteredFlatMatches.map((item) => (
                    <li key={item.id}>{renderToolButton(item)}</li>
                  ))}
                </ul>
              )}
            </div>
          ) : (
            <>
              {pinnedEntries.length > 0 && (
                <div
                  className="border-b pb-3 space-y-1"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div className="flex items-center justify-between px-2.5 pb-0.5">
                    <span
                      className="font-mono text-[10px] font-semibold tracking-[0.08em] uppercase"
                      style={{ color: "var(--accent-primary)" }}
                    >
                      Pinned
                    </span>
                    <span
                      className="font-mono text-[10px] tabular-nums"
                      style={{ color: "var(--ink-muted)" }}
                    >
                      {pinnedEntries.length}
                    </span>
                  </div>
                  <ul className="space-y-0.5">
                    {pinnedEntries.map((item) => (
                      <li key={`pin-${item.id}`}>{renderToolButton(item)}</li>
                    ))}
                  </ul>
                </div>
              )}

              {NAV_GROUPS.map((group) => {
                const expanded = openGroupId === group.id;
                const hasActive = group.items.some((i) => i.id === activeRoute);

                return (
                  <div key={group.id} className="space-y-0.5">
                    <button
                      type="button"
                      onClick={() => toggleGroup(group.id)}
                      aria-expanded={expanded}
                      className="bp-rail-link flex min-h-[40px] w-full items-center justify-between px-2.5 py-1.5 text-left transition-colors cursor-pointer lg:min-h-[32px]"
                    >
                      <span className="flex items-center gap-2">
                        <span
                          className="font-mono text-[10px] font-semibold tracking-[0.08em] tabular-nums"
                          style={{
                            color: hasActive
                              ? "var(--accent-primary)"
                              : "var(--ink-muted)",
                          }}
                        >
                          {group.index}
                        </span>
                        <span
                          className="font-mono text-[11px] font-semibold tracking-[0.06em] uppercase"
                          style={{
                            color: hasActive
                              ? "var(--ink-primary)"
                              : "var(--ink-secondary)",
                          }}
                        >
                          {group.label}
                        </span>
                      </span>
                      <span
                        className="font-mono text-[11px] tabular-nums"
                        style={{ color: "var(--ink-muted)" }}
                      >
                        {expanded ? "[-]" : `[+${group.items.length}]`}
                      </span>
                    </button>

                    {expanded && (
                      <ul className="space-y-0.5 pt-0.5">
                        {group.items.map((item) => (
                          <li key={item.id}>{renderToolButton(item)}</li>
                        ))}
                      </ul>
                    )}
                  </div>
                );
              })}
            </>
          )}
        </nav>

        {/* Rail Footer */}
        <div
          className="border-t p-2.5"
          style={{
            borderColor: "var(--border-subtle)",
            backgroundColor: "var(--surface-elevated)",
          }}
        >
          <button
            type="button"
            onClick={() => handleNavigate("styleguide")}
            aria-current={activeRoute === "styleguide" ? "page" : undefined}
            className="bp-rail-link flex min-h-[38px] w-full items-center justify-between px-2.5 py-1.5 font-mono text-xs transition-colors cursor-pointer"
            style={{
              backgroundColor:
                activeRoute === "styleguide"
                  ? "var(--surface-muted)"
                  : "transparent",
              color:
                activeRoute === "styleguide"
                  ? "var(--accent-primary)"
                  : "var(--ink-secondary)",
              fontWeight: activeRoute === "styleguide" ? 600 : 500,
              borderLeft:
                activeRoute === "styleguide"
                  ? "2px solid var(--accent-primary)"
                  : "2px solid transparent",
            }}
          >
            <span>0-0 Styleguide</span>
            <span>SPEC</span>
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen flex">
      {/* Desktop Sticky Architectural Index Rail */}
      <aside
        className="hidden lg:block lg:w-[264px] lg:shrink-0 lg:sticky lg:top-0 lg:h-screen border-r"
        style={{
          backgroundColor: "var(--surface-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        {renderRailContent()}
      </aside>

      {/* Mobile / Tablet Slide-Over Drawer */}
      {mobileNavOpen && (
        <div className="fixed inset-0 z-50 flex lg:hidden">
          <div
            className="fixed inset-0"
            style={{ backgroundColor: "var(--backdrop-scrim)" }}
            onClick={() => setMobileNavOpen(false)}
            aria-hidden="true"
          />
          <aside
            aria-label="Mobile navigation drawer"
            className="relative z-10 flex h-full w-[min(86vw,300px)] flex-col border-r"
            style={{
              backgroundColor: "var(--surface-card)",
              borderColor: "var(--border-strong)",
            }}
          >
            {renderRailContent()}
          </aside>
        </div>
      )}

      {/* Main Content Column */}
      <div className="flex min-w-0 flex-1 flex-col">
        {/* Ultra-Slim Single-Row Top Bar */}
        <header
          className="sticky top-0 z-30 border-b"
          style={{
            backgroundColor: "var(--surface-card)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="mx-auto flex h-[52px] max-w-6xl items-center justify-between gap-3 px-4 sm:px-6 lg:px-8">
            <div className="flex min-w-0 items-center gap-3">
              <button
                type="button"
                onClick={() => setMobileNavOpen(true)}
                aria-expanded={mobileNavOpen}
                aria-label="Open tool index drawer"
                className="inline-flex min-h-[44px] items-center border px-3 font-mono text-xs font-semibold uppercase cursor-pointer lg:hidden"
                style={{
                  borderColor: "var(--border-default)",
                  color: "var(--ink-primary)",
                  backgroundColor: "var(--surface-elevated)",
                }}
              >
                Menu
              </button>

              <div className="flex min-w-0 items-baseline gap-2 truncate">
                <span
                  className="hidden font-mono text-xs font-semibold tabular-nums sm:inline"
                  style={{ color: "var(--accent-primary)" }}
                >
                  {activeEntry.code}
                </span>
                <span
                  className="hidden font-mono text-xs uppercase sm:inline"
                  style={{ color: "var(--ink-muted)" }}
                >
                  {activeEntry.groupLabel} /
                </span>
                <span
                  className="truncate text-sm font-semibold tracking-[-0.01em] sm:hidden"
                  style={{ color: "var(--ink-primary)" }}
                >
                  {activeEntry.shortLabel}
                </span>
                <span
                  className="hidden truncate text-sm font-semibold tracking-[-0.01em] sm:inline"
                  style={{ color: "var(--ink-primary)" }}
                >
                  {activeEntry.label}
                </span>
              </div>
            </div>

            <div className="flex shrink-0 items-center gap-2">
              <button
                type="button"
                onClick={() => setPaletteOpen(true)}
                className="inline-flex min-h-[44px] items-center gap-2 border px-3 text-xs transition-colors cursor-pointer sm:min-h-[36px]"
                style={{
                  borderColor: "var(--border-subtle)",
                  backgroundColor: "var(--surface-elevated)",
                  color: "var(--ink-secondary)",
                }}
                title="Search all 38 tools (Ctrl+K)"
              >
                <span className="hidden sm:inline">Search tools</span>
                <span className="font-mono uppercase sm:hidden">Find</span>
                <kbd
                  className="hidden border px-1.5 py-0.5 font-mono text-[10px] font-semibold sm:inline"
                  style={{
                    borderColor: "var(--border-subtle)",
                    color: "var(--ink-muted)",
                    backgroundColor: "var(--surface-card)",
                  }}
                >
                  Ctrl+K
                </kbd>
              </button>

              <button
                type="button"
                onClick={onToggleTheme}
                aria-pressed={theme === "dark"}
                aria-label={`Switch to ${theme === "light" ? "dark" : "light"} theme`}
                className="inline-flex min-h-[44px] items-center border px-3 font-mono text-xs font-medium transition-colors cursor-pointer sm:min-h-[36px]"
                style={{
                  borderColor: "var(--border-default)",
                  backgroundColor: "var(--surface-card)",
                  color: "var(--ink-primary)",
                }}
              >
                {theme === "light" ? "Light" : "Dark"}
              </button>
            </div>
          </div>
        </header>

        {/* Focused Direct Tool Workspace */}
        <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-5 sm:px-6 sm:py-7 lg:px-8">
          {activeRoute !== "styleguide" && (
            <div
              className="mb-5 flex flex-wrap items-end justify-between gap-3 border-b pb-4"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="min-w-0 space-y-1">
                <div className="flex items-center gap-2 font-mono text-[11px] font-semibold tracking-[0.07em] uppercase">
                  <span style={{ color: "var(--accent-primary)" }}>
                    {activeEntry.code}
                  </span>
                  <span style={{ color: "var(--ink-muted)" }}>
                    {activeEntry.groupLabel}
                  </span>
                </div>
                <h1
                  className="text-xl font-bold tracking-[-0.02em] sm:text-2xl"
                  style={{ color: "var(--ink-primary)" }}
                >
                  {activeEntry.label}
                </h1>
                <p
                  className="max-w-[66ch] text-sm"
                  style={{ color: "var(--ink-secondary)" }}
                >
                  {activeEntry.description}
                </p>
              </div>

              <button
                type="button"
                onClick={() => togglePin(activeRoute)}
                aria-pressed={isPinned}
                className="inline-flex min-h-[44px] shrink-0 items-center border px-3 font-mono text-xs font-medium uppercase transition-colors cursor-pointer sm:min-h-[36px]"
                style={
                  isPinned
                    ? {
                        borderColor: "var(--accent-primary)",
                        backgroundColor: "var(--surface-muted)",
                        color: "var(--accent-primary)",
                      }
                    : {
                        borderColor: "var(--border-subtle)",
                        backgroundColor: "var(--surface-card)",
                        color: "var(--ink-secondary)",
                      }
                }
                title={
                  isPinned
                    ? "Remove from Pinned quick access"
                    : "Pin this tool to top of sidebar"
                }
              >
                {isPinned ? "[ PINNED ]" : "[ PIN ]"}
              </button>
            </div>
          )}

          {children}
        </main>
      </div>

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        activeRoute={activeRoute}
        onSelectRoute={handleNavigate}
      />
    </div>
  );
}
