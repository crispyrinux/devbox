import { useState } from "react";
import { StatusTag } from "../../components/StatusTag";
import type { CliProbeResult } from "../../lib/types";

interface CliStatusTableProps {
  clis: CliProbeResult[];
  onSavePath: (toolKey: string, customPath: string) => Promise<void>;
}

export function CliStatusTable({ clis, onSavePath }: CliStatusTableProps) {
  const [editingKey, setEditingKey] = useState<string | null>(null);
  const [draftPath, setDraftPath] = useState<string>("");
  const [savingKey, setSavingKey] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);

  function startEdit(cli: CliProbeResult) {
    setEditingKey(cli.binary);
    setDraftPath(cli.custom_path ?? "");
    setSaveError(null);
  }

  async function handleSave(toolKey: string, value: string) {
    setSavingKey(toolKey);
    setSaveError(null);
    try {
      await onSavePath(toolKey, value);
      setEditingKey(null);
      setDraftPath("");
    } catch (err) {
      setSaveError(
        err instanceof Error ? err.message : "Failed saving CLI path."
      );
    } finally {
      setSavingKey(null);
    }
  }

  return (
    <section
      aria-labelledby="cli-heading"
      className="wb-panel p-4 sm:p-5 space-y-3"
    >
      <div>
        <h2 id="cli-heading" className="text-base font-semibold">
          Local CLI Binaries
        </h2>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Detected on PATH or configured local clone/executable path using safe
          direct process execution.
        </p>
      </div>

      {saveError && (
        <p
          role="alert"
          className="rounded-[4px] border px-3 py-2 text-xs font-mono"
          style={{
            borderColor: "var(--status-err)",
            color: "var(--status-err)",
          }}
        >
          {saveError}
        </p>
      )}

      {/* Stacked cards on small screens to prevent horizontal overflow */}
      <div className="space-y-2 md:hidden">
        {clis.map((cli) => {
          const isEditing = editingKey === cli.binary;
          return (
            <div
              key={cli.binary}
              className="rounded-[4px] border p-3 space-y-2"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-semibold">
                  {cli.name}{" "}
                  <span
                    className="font-mono text-xs font-normal"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    ({cli.binary})
                  </span>
                </span>
                <StatusTag
                  tone={cli.available ? "ok" : "neutral"}
                  label={cli.available ? "[OK] Available" : "[MISSING]"}
                />
              </div>
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                {cli.role}
              </p>
              <p
                className="break-all font-mono text-xs"
                style={{ color: "var(--text-primary)" }}
              >
                {cli.version ?? "Not installed"}
              </p>
              {cli.custom_path && (
                <p
                  className="break-all font-mono text-[11px]"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Custom ({cli.source}): {cli.custom_path}
                </p>
              )}

              {isEditing ? (
                <div className="space-y-2 pt-1">
                  <input
                    type="text"
                    value={draftPath}
                    onChange={(e) => setDraftPath(e.target.value)}
                    placeholder={`Path to ${cli.binary} folder or executable`}
                    className="wb-input w-full font-mono text-xs min-h-[44px]"
                  />
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      disabled={savingKey === cli.binary}
                      onClick={() => void handleSave(cli.binary, draftPath)}
                      className="wb-btn-primary text-xs min-h-[44px]"
                    >
                      {savingKey === cli.binary ? "Saving..." : "Save"}
                    </button>
                    {cli.custom_path && (
                      <button
                        type="button"
                        disabled={savingKey === cli.binary}
                        onClick={() => void handleSave(cli.binary, "")}
                        className="wb-btn-secondary text-xs min-h-[44px]"
                      >
                        Reset
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => setEditingKey(null)}
                      className="wb-btn-secondary text-xs min-h-[44px]"
                    >
                      Cancel
                    </button>
                  </div>
                </div>
              ) : (
                <button
                  type="button"
                  onClick={() => startEdit(cli)}
                  className="wb-btn-secondary text-xs min-h-[44px]"
                >
                  {cli.custom_path ? "Edit Path" : "Set Path"}
                </button>
              )}
            </div>
          );
        })}
      </div>

      {/* Structured table on tablet/desktop */}
      <div className="hidden md:block">
        <table className="w-full border-collapse text-left text-sm">
          <thead>
            <tr
              className="border-b text-xs uppercase tracking-wider"
              style={{
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              <th className="py-2 pr-4 font-medium">Tool</th>
              <th className="py-2 pr-4 font-medium">Status</th>
              <th className="py-2 pr-4 font-medium">Detected Version</th>
              <th className="py-2 pr-4 font-medium">Role &amp; Path</th>
              <th className="py-2 font-medium text-right">Config</th>
            </tr>
          </thead>
          <tbody>
            {clis.map((cli) => {
              const isEditing = editingKey === cli.binary;
              return (
                <tr
                  key={cli.binary}
                  className="border-b last:border-b-0"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <td className="py-3 pr-4 align-top">
                    <div className="font-medium">{cli.name}</div>
                    <div
                      className="font-mono text-xs"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {cli.binary}
                    </div>
                  </td>
                  <td className="py-3 pr-4 align-top whitespace-nowrap">
                    <StatusTag
                      tone={cli.available ? "ok" : "neutral"}
                      label={cli.available ? "[OK] Available" : "[MISSING]"}
                    />
                  </td>
                  <td className="py-3 pr-4 align-top font-mono text-xs break-all max-w-xs">
                    {cli.version ?? "Not installed"}
                  </td>
                  <td
                    className="py-3 pr-4 align-top text-xs space-y-1.5"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    <div>{cli.role}</div>
                    {cli.custom_path && !isEditing && (
                      <div
                        className="font-mono text-[11px] break-all"
                        style={{ color: "var(--text-primary)" }}
                      >
                        [{cli.source}] {cli.custom_path}
                      </div>
                    )}
                    {isEditing && (
                      <div className="flex flex-wrap items-center gap-2 pt-1">
                        <input
                          type="text"
                          value={draftPath}
                          onChange={(e) => setDraftPath(e.target.value)}
                          placeholder={`e.g. C:\\Kuliah\\Github\\${cli.binary}`}
                          aria-label={`Custom path for ${cli.name}`}
                          className="wb-input flex-1 min-w-[220px] font-mono text-xs min-h-[44px]"
                        />
                        <button
                          type="button"
                          disabled={savingKey === cli.binary}
                          onClick={() => void handleSave(cli.binary, draftPath)}
                          className="wb-btn-primary text-xs min-h-[44px]"
                        >
                          {savingKey === cli.binary ? "Saving..." : "Save"}
                        </button>
                        {cli.custom_path && (
                          <button
                            type="button"
                            disabled={savingKey === cli.binary}
                            onClick={() => void handleSave(cli.binary, "")}
                            className="wb-btn-secondary text-xs min-h-[44px]"
                          >
                            Reset
                          </button>
                        )}
                        <button
                          type="button"
                          onClick={() => setEditingKey(null)}
                          className="wb-btn-secondary text-xs min-h-[44px]"
                        >
                          Cancel
                        </button>
                      </div>
                    )}
                  </td>
                  <td className="py-3 align-top text-right whitespace-nowrap">
                    {!isEditing && (
                      <button
                        type="button"
                        onClick={() => startEdit(cli)}
                        className="wb-btn-secondary text-xs min-h-[44px]"
                      >
                        {cli.custom_path ? "Edit Path" : "Set Path"}
                      </button>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
}
