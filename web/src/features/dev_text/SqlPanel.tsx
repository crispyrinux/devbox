import { useState, type FormEvent } from "react";
import { formatSql } from "../../lib/api";
import type { SqlFormatResponse } from "../../lib/types";

export function SqlPanel() {
  const [sql, setSql] = useState("");
  const [indent, setIndent] = useState<number>(2);
  const [uppercase, setUppercase] = useState(true);
  const [result, setResult] = useState<SqlFormatResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!sql.trim()) {
      setError("Paste a SQL query before formatting.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = await formatSql({ sql, indent, uppercase });
      setResult(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "SQL formatting failed.");
      setResult(null);
    } finally {
      setLoading(false);
    }
  }

  async function handleCopy() {
    if (!result) return;
    try {
      await navigator.clipboard.writeText(result.formatted);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  return (
    <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
      <div>
        <h2 className="text-base font-semibold">SQL Formatter</h2>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Format single-line Prisma, GORM, or raw SQL logs into readable indented statements.
        </p>
      </div>

      <div className="flex flex-wrap items-end gap-4">
        <div>
          <label
            htmlFor="sql-indent"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Indent
          </label>
          <select
            id="sql-indent"
            value={indent}
            onChange={(e) => setIndent(Number.parseInt(e.target.value, 10))}
            className="wb-input"
          >
            <option value={2}>2 spaces</option>
            <option value={4}>4 spaces</option>
          </select>
        </div>

        <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={uppercase}
            onChange={(e) => setUppercase(e.target.checked)}
            className="h-4 w-4 accent-[var(--accent-primary)]"
          />
          <span>Uppercase SQL keywords</span>
        </label>

        <button type="submit" disabled={loading} className="wb-btn-primary">
          {loading ? "Formatting..." : "Format SQL"}
        </button>

        <button
          type="button"
          disabled={loading}
          onClick={() => {
            setSql("");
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
            htmlFor="sql-input"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Raw SQL
          </label>
          <textarea
            id="sql-input"
            rows={10}
            value={sql}
            onChange={(e) => {
              setSql(e.target.value);
              if (error) setError(null);
            }}
            placeholder="select u.id, u.email from users u join roles r on r.id = u.role_id where u.active = true"
            className="wb-input w-full font-mono text-sm"
          />
        </div>

        <div className="min-w-0 space-y-1">
          <div className="flex items-center justify-between gap-2">
            <label
              htmlFor="sql-output"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Formatted SQL
            </label>
            {result && (
              <span
                className="font-mono text-xs tabular-nums"
                style={{ color: "var(--text-secondary)" }}
              >
                {result.line_count} lines
              </span>
            )}
          </div>
          <textarea
            id="sql-output"
            rows={10}
            readOnly
            value={result?.formatted ?? ""}
            placeholder="Formatted SQL appears here."
            className="wb-input w-full font-mono text-sm"
          />
          <div className="pt-1">
            <button
              type="button"
              disabled={!result}
              onClick={handleCopy}
              className="wb-btn-secondary text-xs"
            >
              {copied ? "Copied" : "Copy SQL"}
            </button>
          </div>
        </div>
      </div>
    </form>
  );
}
