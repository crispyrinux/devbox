import { useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { testRegex } from "../../lib/api";
import type { RegexTestResponse } from "../../lib/types";

export function RegexPanel() {
  const [pattern, setPattern] = useState("");
  const [text, setText] = useState("");
  const [caseInsensitive, setCaseInsensitive] = useState(false);
  const [multiline, setMultiline] = useState(true);
  const [dotNewline, setDotNewline] = useState(false);
  const [replaceWith, setReplaceWith] = useState("");
  const [useReplace, setUseReplace] = useState(false);

  const [result, setResult] = useState<RegexTestResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!pattern) {
      setError("Enter a regex pattern before testing.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = await testRegex({
        pattern,
        text,
        case_insensitive: caseInsensitive,
        multiline,
        dot_matches_new_line: dotNewline,
        replace_with: useReplace ? replaceWith : undefined,
      });
      setResult(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Regex evaluation failed.");
      setResult(null);
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="space-y-5">
      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div>
          <h2 className="text-base font-semibold">Regex Tester</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Test patterns (including lookahead/lookbehind) with capture groups and replacement preview.
          </p>
        </div>

        <div>
          <label
            htmlFor="regex-pattern"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Pattern
          </label>
          <input
            id="regex-pattern"
            type="text"
            value={pattern}
            onChange={(e) => {
              setPattern(e.target.value);
              if (error) setError(null);
            }}
            placeholder="^(\+62|0)8\d{8,11}$"
            className="wb-input w-full font-mono text-sm"
          />
        </div>

        <div className="flex flex-wrap items-center gap-4">
          <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={caseInsensitive}
              onChange={(e) => setCaseInsensitive(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent-primary)]"
            />
            <span className="font-mono text-xs">i (case-insensitive)</span>
          </label>
          <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={multiline}
              onChange={(e) => setMultiline(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent-primary)]"
            />
            <span className="font-mono text-xs">m (multiline ^/$)</span>
          </label>
          <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={dotNewline}
              onChange={(e) => setDotNewline(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent-primary)]"
            />
            <span className="font-mono text-xs">s (. matches newline)</span>
          </label>
          <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={useReplace}
              onChange={(e) => setUseReplace(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent-primary)]"
            />
            <span className="text-xs">Preview replacement</span>
          </label>
        </div>

        {useReplace && (
          <div>
            <label
              htmlFor="regex-replace"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Replacement template (supports $1, $2)
            </label>
            <input
              id="regex-replace"
              type="text"
              value={replaceWith}
              onChange={(e) => setReplaceWith(e.target.value)}
              placeholder="[REDACTED]"
              className="wb-input w-full font-mono text-sm"
            />
          </div>
        )}

        <div>
          <label
            htmlFor="regex-text"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Test text
          </label>
          <textarea
            id="regex-text"
            rows={5}
            value={text}
            onChange={(e) => setText(e.target.value)}
            placeholder="+6281234567890"
            className="wb-input w-full font-mono text-sm"
          />
        </div>

        <div className="flex flex-wrap gap-2">
          <button type="submit" disabled={loading} className="wb-btn-primary">
            {loading ? "Testing..." : "Test Regex"}
          </button>
          <button
            type="button"
            disabled={loading}
            onClick={() => {
              setPattern("");
              setText("");
              setReplaceWith("");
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
      </form>

      {!result && !loading && (
        <div
          className="wb-panel p-5 text-sm"
          style={{ color: "var(--text-secondary)" }}
        >
          Enter a regex pattern and sample text above to inspect matches and capture groups.
        </div>
      )}

      {result && (
        <section aria-label="Regex match results" className="wb-panel p-4 sm:p-5 space-y-4">
          <div className="flex flex-wrap items-center gap-2">
            <StatusTag
              tone={result.match_count > 0 ? "ok" : "neutral"}
              label={
                result.match_count > 0
                  ? `[MATCHES: ${result.match_count}]`
                  : "[NO MATCHES]"
              }
            />
            {result.truncated && (
              <span
                className="font-mono text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                Showing first 500 matches.
              </span>
            )}
          </div>

          {result.matches.length > 0 && (
            <ul className="space-y-2">
              {result.matches.map((m, idx) => (
                <li
                  key={`${m.start}-${m.end}-${idx}`}
                  className="rounded-[4px] border p-3 space-y-1.5"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <code className="break-all font-mono text-sm font-semibold">
                      {m.text}
                    </code>
                    <span
                      className="font-mono text-xs tabular-nums"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      bytes {m.start}..{m.end}
                    </span>
                  </div>
                  {m.groups.length > 0 && (
                    <div className="flex flex-wrap gap-1.5">
                      {m.groups.map((grp, gIdx) => (
                        <span key={gIdx} className="wb-chip font-mono">
                          ${gIdx + 1}: {grp ?? "null"}
                        </span>
                      ))}
                    </div>
                  )}
                </li>
              ))}
            </ul>
          )}

          {result.replaced !== null && (
            <div className="space-y-1">
              <span
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Replacement preview
              </span>
              <pre
                className="max-w-full overflow-x-auto rounded-[4px] border p-3 font-mono text-xs"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {result.replaced}
              </pre>
            </div>
          )}
        </section>
      )}
    </div>
  );
}
