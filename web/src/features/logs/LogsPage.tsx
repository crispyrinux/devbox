import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { StatusTag } from "../../components/StatusTag";
import { clearSystemLogs, fetchSystemLogs } from "../../lib/api";
import type { LogCounts, LogEntry, LogLevel } from "../../lib/types";

type LevelFilter = "all" | "info" | "warn" | "error";

const FILTER_OPTIONS: Array<{ id: LevelFilter; label: string }> = [
  { id: "all", label: "All Events" },
  { id: "info", label: "Info Only" },
  { id: "warn", label: "Warn & Error" },
  { id: "error", label: "Errors Only" },
];

const MAX_CLIENT_ENTRIES = 1000;

function formatLocalTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleTimeString([], {
    hour12: false,
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

function levelBadgeTone(level: LogLevel): "ok" | "accent" | "err" | "neutral" {
  switch (level) {
    case "error":
      return "err";
    case "warn":
      return "accent";
    case "info":
      return "ok";
    case "debug":
    case "trace":
      return "neutral";
  }
}

function formatEntryAsText(entry: LogEntry): string {
  const base = `[${entry.timestamp}] [${entry.level.toUpperCase()}] ${entry.target}: ${entry.message}`;
  return entry.fields ? `${base} (${entry.fields})` : base;
}

export function LogsPage() {
  const scrollBoxRef = useRef<HTMLDivElement | null>(null);
  const esRef = useRef<EventSource | null>(null);

  const [entries, setEntries] = useState<LogEntry[]>([]);
  const [counts, setCounts] = useState<LogCounts>({
    total: 0,
    info: 0,
    warn: 0,
    error: 0,
  });
  const [levelFilter, setLevelFilter] = useState<LevelFilter>("all");
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [liveEnabled, setLiveEnabled] = useState<boolean>(true);
  const [streamConnected, setStreamConnected] = useState<boolean>(false);
  const [autoScroll, setAutoScroll] = useState<boolean>(true);
  const [loading, setLoading] = useState<boolean>(true);
  const [clearing, setClearing] = useState<boolean>(false);
  const [copied, setCopied] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const loadSnapshot = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetchSystemLogs({ limit: 500 });
      setEntries(res.entries);
      setCounts(res.counts);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to load activity logs."
      );
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadSnapshot();
  }, [loadSnapshot]);

  useEffect(() => {
    if (!liveEnabled) {
      if (esRef.current) {
        esRef.current.close();
        esRef.current = null;
      }
      setStreamConnected(false);
      return;
    }

    const source = new EventSource("/api/system/logs/stream");
    esRef.current = source;

    source.onopen = () => {
      setStreamConnected(true);
    };

    source.addEventListener("log", (evt: MessageEvent<string>) => {
      setStreamConnected(true);
      try {
        const incoming = JSON.parse(evt.data) as LogEntry;
        if (!incoming || typeof incoming.seq !== "number") return;

        setEntries((prev) => {
          if (prev.some((item) => item.seq === incoming.seq)) {
            return prev;
          }
          const next = [...prev, incoming];
          if (next.length > MAX_CLIENT_ENTRIES) {
            return next.slice(next.length - MAX_CLIENT_ENTRIES);
          }
          return next;
        });

        setCounts((prev) => ({
          total: Math.min(prev.total + 1, MAX_CLIENT_ENTRIES),
          info: prev.info + (incoming.level === "info" ? 1 : 0),
          warn: prev.warn + (incoming.level === "warn" ? 1 : 0),
          error: prev.error + (incoming.level === "error" ? 1 : 0),
        }));
      } catch {
        // Ignore malformed SSE chunks
      }
    });

    source.onerror = () => {
      setStreamConnected(false);
    };

    return () => {
      source.close();
      esRef.current = null;
      setStreamConnected(false);
    };
  }, [liveEnabled]);

  const filteredEntries = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return entries.filter((item) => {
      if (levelFilter === "info" && item.level !== "info") return false;
      if (
        levelFilter === "warn" &&
        item.level !== "warn" &&
        item.level !== "error"
      ) {
        return false;
      }
      if (levelFilter === "error" && item.level !== "error") return false;

      if (!q) return true;
      return (
        item.message.toLowerCase().includes(q) ||
        item.target.toLowerCase().includes(q) ||
        (item.fields ? item.fields.toLowerCase().includes(q) : false)
      );
    });
  }, [entries, levelFilter, searchQuery]);

  useEffect(() => {
    if (autoScroll && scrollBoxRef.current) {
      scrollBoxRef.current.scrollTop = scrollBoxRef.current.scrollHeight;
    }
  }, [filteredEntries.length, autoScroll]);

  async function handleClear() {
    setClearing(true);
    setError(null);
    try {
      await clearSystemLogs();
      setEntries([]);
      setCounts({ total: 0, info: 0, warn: 0, error: 0 });
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed clearing logs.");
    } finally {
      setClearing(false);
    }
  }

  async function handleCopyVisible() {
    const text = filteredEntries.map(formatEntryAsText).join("\n");
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // Ignore clipboard failures in restricted contexts
    }
  }

  function handleDownloadLog() {
    const text = filteredEntries.map(formatEntryAsText).join("\n");
    if (!text) return;
    const blob = new Blob([text + "\n"], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = `devbox-logs-${new Date().toISOString().slice(0, 19).replace(/:/g, "-")}.log`;
    link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  return (
    <div className="space-y-5">
      <section className="wb-panel p-4 sm:p-5 space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-base font-semibold tracking-tight">
                Live Activity &amp; Error Logs
              </h1>
              <StatusTag
                tone={liveEnabled ? (streamConnected ? "ok" : "accent") : "neutral"}
                label={
                  liveEnabled
                    ? streamConnected
                      ? "LIVE STREAM"
                      : "CONNECTING"
                    : "PAUSED"
                }
              />
            </div>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Real-time server HTTP requests, background job transitions, CLI errors, and API rejections kept safely in memory (sensitive fields redacted).
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 font-mono text-xs tabular-nums">
            <StatusTag tone="neutral" label={`TOTAL: ${counts.total}`} />
            <StatusTag
              tone={counts.error > 0 ? "err" : "neutral"}
              label={`ERRORS: ${counts.error}`}
            />
            <StatusTag
              tone={counts.warn > 0 ? "accent" : "neutral"}
              label={`WARNS: ${counts.warn}`}
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {FILTER_OPTIONS.map((opt) => {
            const active = levelFilter === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                aria-pressed={active}
                onClick={() => setLevelFilter(opt.id)}
                className="min-h-[44px] rounded-[4px] border px-3 py-2 text-xs font-medium cursor-pointer"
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
                        color: "var(--text-secondary)",
                      }
                }
              >
                {opt.label}
              </button>
            );
          })}

          <div className="flex-1 min-w-[200px]">
            <input
              type="search"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search message, module, error..."
              aria-label="Search logs"
              className="wb-input w-full min-h-[44px] font-mono text-xs"
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setLiveEnabled((v) => !v)}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            {liveEnabled ? "Pause Live Stream" : "Resume Live Stream"}
          </button>
          <button
            type="button"
            onClick={() => setAutoScroll((v) => !v)}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            {autoScroll ? "Auto-scroll: ON" : "Auto-scroll: OFF"}
          </button>
          <button
            type="button"
            onClick={() => void loadSnapshot()}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            Refresh
          </button>
          <button
            type="button"
            disabled={filteredEntries.length === 0}
            onClick={() => void handleCopyVisible()}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            {copied ? "Copied Logs" : "Copy Visible"}
          </button>
          <button
            type="button"
            disabled={filteredEntries.length === 0}
            onClick={handleDownloadLog}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            Download .log
          </button>
          <button
            type="button"
            disabled={clearing || entries.length === 0}
            onClick={() => void handleClear()}
            className="wb-btn-secondary text-xs min-h-[44px]"
            style={{ color: "var(--status-err)" }}
          >
            {clearing ? "Clearing..." : "Clear Logs"}
          </button>
        </div>

        {error && (
          <p role="alert" className="text-xs font-mono" style={{ color: "var(--status-err)" }}>
            {error}
          </p>
        )}
      </section>

      <section className="wb-panel p-3 sm:p-4 space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2 text-xs font-mono tabular-nums" style={{ color: "var(--text-secondary)" }}>
          <span>
            Showing {filteredEntries.length} of {entries.length} buffered events
          </span>
          <span>Ring buffer cap: {MAX_CLIENT_ENTRIES}</span>
        </div>

        <div
          ref={scrollBoxRef}
          className="max-h-[540px] overflow-y-auto rounded-[4px] border divide-y font-mono text-xs"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-subtle)",
          }}
        >
          {loading && entries.length === 0 ? (
            <div className="p-4 text-xs" style={{ color: "var(--text-secondary)" }}>
              Loading server logs...
            </div>
          ) : filteredEntries.length === 0 ? (
            <div className="p-4 text-xs" style={{ color: "var(--text-secondary)" }}>
              No log events match the active filter yet. Run any tool or trigger an action to see live activity here.
            </div>
          ) : (
            filteredEntries.map((entry) => {
              const isError = entry.level === "error";
              const isWarn = entry.level === "warn";
              return (
                <div
                  key={entry.seq}
                  className="p-2.5 sm:px-3 space-y-1 min-w-0"
                  style={{
                    borderColor: "var(--border-subtle)",
                    backgroundColor: isError
                      ? "color-mix(in srgb, var(--status-err) 8%, transparent)"
                      : isWarn
                        ? "color-mix(in srgb, var(--accent-primary) 7%, transparent)"
                        : undefined,
                  }}
                >
                  <div className="flex flex-wrap items-center gap-2 min-w-0">
                    <span
                      className="tabular-nums shrink-0 text-[11px]"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      #{entry.seq} · {formatLocalTime(entry.timestamp)}
                    </span>
                    <StatusTag
                      tone={levelBadgeTone(entry.level)}
                      label={entry.level.toUpperCase()}
                    />
                    <span
                      className="text-[11px] break-all min-w-0"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {entry.target}
                    </span>
                  </div>

                  <p className="text-xs break-words font-medium" style={{ color: "var(--text-primary)" }}>
                    {entry.message}
                  </p>

                  {entry.fields && (
                    <p
                      className="text-[11px] break-all whitespace-pre-wrap"
                      style={{
                        color: isError ? "var(--status-err)" : "var(--text-secondary)",
                      }}
                    >
                      {entry.fields}
                    </p>
                  )}
                </div>
              );
            })
          )}
        </div>
      </section>
    </div>
  );
}
