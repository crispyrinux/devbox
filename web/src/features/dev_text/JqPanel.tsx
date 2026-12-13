import { useState, type FormEvent } from "react";
import { runJqQuery } from "../../lib/api";
import type { JqResponse } from "../../lib/types";

const SAMPLE_API_JSON = JSON.stringify(
  {
    data: [
      { id: 1, name: "Parangtritis", category: "pantai", district: "Bantul" },
      { id: 2, name: "Kaliurang", category: "gunung", district: "Sleman" },
      { id: 3, name: "Glagah", category: "pantai", district: "Kulon Progo" },
    ],
  },
  null,
  2
);

export function JqPanel() {
  const [jsonInput, setJsonInput] = useState("");
  const [query, setQuery] = useState(".");
  const [result, setResult] = useState<JqResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!jsonInput.trim()) {
      setError("Paste a JSON document before running a query.");
      return;
    }
    if (!query.trim()) {
      setError("Enter a jq query expression (e.g. .data[] | .name).");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = await runJqQuery({
        json_input: jsonInput,
        query: query.trim(),
      });
      setResult(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Query execution failed.");
      setResult(null);
    } finally {
      setLoading(false);
    }
  }

  function handleLoadSample() {
    setJsonInput(SAMPLE_API_JSON);
    setQuery('.data[] | select(.category == "pantai") | .name');
    setError(null);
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
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <h2 className="text-base font-semibold">jq Query Playground</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Filter and transform JSON locally with paths (<code>.data[]</code>),{" "}
            <code>select(...)</code>, <code>map(...)</code>, and builtins.
          </p>
        </div>

        <button
          type="button"
          onClick={handleLoadSample}
          className="wb-btn-secondary text-xs"
        >
          Load sample API JSON
        </button>
      </div>

      <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
        <div className="md:col-span-9">
          <label
            htmlFor="jq-query-input"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            jq expression
          </label>
          <input
            id="jq-query-input"
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              if (error) setError(null);
            }}
            placeholder='.data[] | select(.category == "pantai") | .name'
            className="wb-input w-full font-mono text-sm"
          />
        </div>

        <div className="flex items-end gap-2 md:col-span-3">
          <button type="submit" disabled={loading} className="wb-btn-primary w-full">
            {loading ? "Running..." : "Run Query"}
          </button>
        </div>
      </div>

      {error && (
        <div
          role="alert"
          className="rounded-[4px] border px-3 py-2 font-mono text-xs"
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
            htmlFor="jq-json-input"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            JSON document
          </label>
          <textarea
            id="jq-json-input"
            rows={10}
            value={jsonInput}
            onChange={(e) => {
              setJsonInput(e.target.value);
              if (error) setError(null);
            }}
            placeholder='{"items": [{"id": 1, "name": "item"}]}'
            className="wb-input w-full font-mono text-sm"
          />
        </div>

        <div className="min-w-0 space-y-1">
          <div className="flex items-center justify-between gap-2">
            <label
              htmlFor="jq-output"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Query output
            </label>
            {result && (
              <span
                className="font-mono text-xs tabular-nums"
                style={{ color: "var(--text-secondary)" }}
              >
                {result.count} {result.count === 1 ? "result" : "results"}
              </span>
            )}
          </div>
          <textarea
            id="jq-output"
            rows={10}
            readOnly
            value={result ? result.formatted || "(empty stream)" : ""}
            placeholder="Query results appear here."
            className="wb-input w-full font-mono text-sm"
          />
          <div className="pt-1">
            <button
              type="button"
              disabled={!result || !result.formatted}
              onClick={handleCopy}
              className="wb-btn-secondary text-xs"
            >
              {copied ? "Copied" : "Copy output"}
            </button>
          </div>
        </div>
      </div>
    </form>
  );
}
