import type { Theme } from "../hooks/useTheme";

export type ActiveView = "inbox" | "crypto" | "auth" | "qr" | "text" | "images" | "media" | "docs" | "files" | "specialist" | "network" | "jobs" | "ai" | "system";

interface TopBarProps {
  activeView: ActiveView;
  onSelectView: (view: ActiveView) => void;
  theme: Theme;
  onToggleTheme: () => void;
}

const NAV_ITEMS: Array<{ id: ActiveView; label: string }> = [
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
  { id: "ai", label: "AI Settings" },
  { id: "system", label: "System & Tools" },
];

export function TopBar({
  activeView,
  onSelectView,
  theme,
  onToggleTheme,
}: TopBarProps) {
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

          <nav aria-label="Primary sections" className="flex flex-wrap items-center gap-2">
            {NAV_ITEMS.map((item) => {
              const active = activeView === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onSelectView(item.id)}
                  aria-current={active ? "page" : undefined}
                  className="min-h-[44px] rounded-[4px] border px-3 py-2 text-sm font-medium transition-[border-color] cursor-pointer"
                  style={
                    active
                      ? {
                          backgroundColor: "var(--accent-primary)",
                          borderColor: "var(--accent-primary)",
                          color: "var(--accent-ink)",
                        }
                      : {
                          backgroundColor: "var(--bg-elevated)",
                          borderColor: "var(--border-default)",
                          color: "var(--text-primary)",
                        }
                  }
                >
                  {item.label}
                </button>
              );
            })}
          </nav>
        </div>

        <button
          type="button"
          onClick={onToggleTheme}
          aria-pressed={theme === "dark"}
          aria-label={`Switch to ${theme === "light" ? "dark" : "light"} theme`}
          className="wb-btn-secondary font-mono text-xs"
        >
          Theme: {theme === "light" ? "Light" : "Dark"}
        </button>
      </div>
    </header>
  );
}
