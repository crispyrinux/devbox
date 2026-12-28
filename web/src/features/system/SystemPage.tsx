import { useCallback, useEffect, useState } from "react";
import {
  fetchSystemStatus,
  fetchToolsCatalog,
  triggerTempCleanup,
  updateAppPreferences,
  updateCliPath,
} from "../../lib/api";
import type {
  CleanupReport,
  SystemStatusResponse,
  ToolMeta,
} from "../../lib/types";
import { CliStatusTable } from "./CliStatusTable";
import { PreferencesPanel } from "./PreferencesPanel";
import { ToolRegistryList } from "./ToolRegistryList";

interface SystemPageProps {
  onOpenTool: (toolId: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function SystemPage({ onOpenTool }: SystemPageProps) {
  const [status, setStatus] = useState<SystemStatusResponse | null>(null);
  const [tools, setTools] = useState<ToolMeta[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [cleaning, setCleaning] = useState(false);
  const [cleanupNotice, setCleanupNotice] = useState<string | null>(null);

  const loadSystemData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [sysData, toolData] = await Promise.all([
        fetchSystemStatus(),
        fetchToolsCatalog(),
      ]);
      setStatus(sysData);
      setTools(toolData);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to inspect local system."
      );
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadSystemData();
  }, [loadSystemData]);

  async function handleCleanTemp() {
    setCleaning(true);
    setCleanupNotice(null);
    try {
      const report: CleanupReport = await triggerTempCleanup(true);
      setCleanupNotice(
        `Removed ${report.removed_entries} temp entries (${formatBytes(report.freed_bytes)} freed).`
      );
      await loadSystemData();
    } catch (err) {
      setCleanupNotice(
        err instanceof Error ? err.message : "Temp cleanup failed."
      );
    } finally {
      setCleaning(false);
    }
  }

  if (loading) {
    return (
      <div
        role="status"
        className="wb-panel p-6 text-sm"
        style={{ color: "var(--text-secondary)" }}
      >
        Checking local CLI binaries and storage status...
      </div>
    );
  }

  if (error || !status) {
    return (
      <div
        role="alert"
        className="wb-panel flex flex-wrap items-center justify-between gap-3 p-5"
        style={{ borderColor: "var(--status-err)" }}
      >
        <div className="space-y-1">
          <p className="font-semibold" style={{ color: "var(--status-err)" }}>
            Failed to load system status
          </p>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            {error ?? "Unknown system error."}
          </p>
        </div>
        <button
          type="button"
          onClick={() => void loadSystemData()}
          className="wb-btn-secondary"
        >
          Retry
        </button>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <section className="wb-panel p-4 sm:p-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="space-y-1">
            <h2 className="text-base font-semibold tracking-tight">
              Runtime &amp; Temp Storage
            </h2>
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              Bound strictly to{" "}
              <code className="font-mono">{status.bind}</code>. Saved inbox entries:{" "}
              <span className="font-mono tabular-nums font-medium">
                {status.inbox_count}
              </span>
              .
            </p>
          </div>

          <button
            type="button"
            onClick={() => void loadSystemData()}
            className="wb-btn-secondary"
          >
            Re-scan environment
          </button>
        </div>

        <div
          className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-[4px] border p-3.5"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="min-w-0 space-y-1">
            <p className="text-sm font-medium">Temporary scratch directory</p>
            <p
              className="break-all font-mono text-xs"
              style={{ color: "var(--text-secondary)" }}
            >
              {status.temp.root_dir}
            </p>
            <p className="font-mono text-xs tabular-nums">
              {status.temp.entry_count} files, {formatBytes(status.temp.total_bytes)}
            </p>
          </div>

          <button
            type="button"
            disabled={cleaning}
            onClick={handleCleanTemp}
            className="wb-btn-secondary"
          >
            {cleaning ? "Cleaning..." : "Clean Temp Now"}
          </button>
        </div>

        {cleanupNotice && (
          <p
            role="status"
            className="mt-3 font-mono text-xs"
            style={{ color: "var(--text-primary)" }}
          >
            {cleanupNotice}
          </p>
        )}
      </section>

      <PreferencesPanel
        preferences={status.preferences}
        onSave={async (next) => {
          const updated = await updateAppPreferences(next);
          setStatus((prev) =>
            prev ? { ...prev, preferences: updated } : prev
          );
        }}
      />

      <CliStatusTable
        clis={status.cli_tools}
        onSavePath={async (toolKey, customPath) => {
          const updatedClis = await updateCliPath(toolKey, customPath);
          setStatus((prev) =>
            prev ? { ...prev, cli_tools: updatedClis } : prev
          );
        }}
      />

      <ToolRegistryList tools={tools} onOpenTool={onOpenTool} />
    </div>
  );
}
