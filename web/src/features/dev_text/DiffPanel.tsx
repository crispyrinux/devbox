import { useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { computeDiff } from "../../lib/api";
import type { DiffMode, DiffResponse } from "../../lib/types";

export function DiffPanel() {
  const [left, setLeft] = useState("");
  const [right, setRight] = useState("");
  const [mode, setMode] = useState<DiffMode>("lines");
  const [ignoreWhitespace, setIgnoreWhitespace] = useState(false);

  const [result, setResult] = useState<DiffResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setLoading(true);
    setError(null);
    try {
      const data = await computeDiff({
        left,
        right,
        mode,
        ignore_whitespace: ignoreWhitespace,
      });
      setResult(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to compute diff.");
      setResult(null);
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="space-y-5">
      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div>
          <h2 className="text-base font-semibold">Text Diff</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Compare .env files, configs, or API payloads line by line or word by word.
          </p>
        </div>

        <div className="flex flex-wrap items-end gap-4">
          <div>
            <label
              htmlFor="diff-mode"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Diff mode
            </label>
            <select
              id="diff-mode"
              value={mode}
              onChange={(e) => setMode(e.target.value as DiffMode)}
              className="wb-input"
            >
              <option value="lines">Line by line</option>
              <option value="words">Word by word</option>
            </select>
          </div>

          <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={ignoreWhitespace}
              disabled={mode !== "lines"}
              onChange={(e) => setIgnoreWhitespace(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent-primary)]"
            />
            <span>Ignore line whitespace</span>
          </label>

          <button type="submit" disabled={loading} className="wb-btn-primary">
            {loading ? "Comparing..." : "Compare Text"}
          </button>

          <button
            type="button"
            disabled={loading}
            onClick={() => {
              setLeft("");
              setRight("");
              setResult(null);
              setError(null);
            }}
            className="wb-btn-secondary"
          >
            Clear
          </button>
        </div>

        {error && (
          <div
            role="alert"
            className="rounded-[4px] border px-3 py-2 text-sm"
            style={{
              borderColor: "var(--status-err)",
              color: "var(--status-err)",
              backgroundColor: "var(--bg-elevated)",
            }}
          >
            {error}
          </div>
        )}

        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          <div className="min-w-0">
            <label
              htmlFor="diff-left"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Original (left)
            </label>
            <textarea
              id="diff-left"
              rows={8}
              value={left}
              onChange={(e) => setLeft(e.target.value)}
              placeholder="PORT=3000"
              className="wb-input w-full font-mono text-sm"
            />
          </div>

          <div className="min-w-0">
            <label
              htmlFor="diff-right"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Modified (right)
            </label>
            <textarea
              id="diff-right"
              rows={8}
              value={right}
              onChange={(e) => setRight(e.target.value)}
              placeholder="PORT=3001"
              className="wb-input w-full font-mono text-sm"
            />
          </div>
        </div>
      </form>

      {!result && !loading && (
        <div
          className="wb-panel p-5 text-sm"
          style={{ color: "var(--text-secondary)" }}
        >
          Paste original and modified text above, then press Compare Text.
        </div>
      )}

      {result && (
        <section aria-label="Diff result" className="wb-panel p-4 sm:p-5 space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <StatusTag tone="ok" label={`+${result.added} added`} />
            <StatusTag tone="err" label={`-${result.removed} removed`} />
            <StatusTag tone="neutral" label={`=${result.unchanged} unchanged`} />
          </div>

          {mode === "lines" ? (
            <div
              className="max-w-full overflow-x-auto rounded-[4px] border font-mono text-xs"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
              }}
            >
              {result.chunks.map((chunk, idx) => {
                const marker =
                  chunk.tag === "insert"
                    ? "+"
                    : chunk.tag === "delete"
                      ? "-"
                      : "=";
                const color =
                  chunk.tag === "insert"
                    ? "var(--status-ok)"
                    : chunk.tag === "delete"
                      ? "var(--status-err)"
                      : "var(--text-primary)";
                return (
                  <div
                    key={idx}
                    className="flex items-start gap-3 border-b px-3 py-1 last:border-b-0"
                    style={{
                      borderColor: "var(--border-subtle)",
                      color,
                    }}
                  >
                    <span
                      className="w-14 shrink-0 select-none tabular-nums"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {chunk.old_index ?? "."} / {chunk.new_index ?? "."}
                    </span>
                    <span className="w-3 shrink-0 font-semibold">{marker}</span>
                    <span className="whitespace-pre-wrap break-all">
                      {chunk.value}
                    </span>
                  </div>
                );
              })}
            </div>
          ) : (
            <div
              className="rounded-[4px] border p-3 font-mono text-xs leading-relaxed break-words"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
              }}
            >
              {result.chunks.map((chunk, idx) => {
                if (chunk.tag === "insert") {
                  return (
                    <ins
                      key={idx}
                      className="rounded-[2px] border px-1 no-underline"
                      style={{
                        borderColor: "var(--status-ok)",
                        color: "var(--status-ok)",
                      }}
                    >
                      +{chunk.value}
                    </ins>
                  );
                }
                if (chunk.tag === "delete") {
                  return (
                    <del
                      key={idx}
                      className="rounded-[2px] border px-1"
                      style={{
                        borderColor: "var(--status-err)",
                        color: "var(--status-err)",
                      }}
                    >
                      -{chunk.value}
                    </del>
                  );
                }
                return <span key={idx}>{chunk.value}</span>;
              })}
            </div>
          )}
        </section>
      )}
    </div>
  );
}
