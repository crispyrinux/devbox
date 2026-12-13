import { useState, type FormEvent } from "react";
import { formatStructured } from "../../lib/api";
import type { StructuredFormat, StructuredResponse } from "../../lib/types";

const FORMAT_OPTIONS: Array<{ value: StructuredFormat; label: string }> = [
  { value: "json", label: "JSON" },
  { value: "yaml", label: "YAML" },
  { value: "toml", label: "TOML" },
];

export function StructuredPanel() {
  const [inputFormat, setInputFormat] = useState<StructuredFormat>("json");
  const [outputFormat, setOutputFormat] = useState<StructuredFormat>("json");
  const [indent, setIndent] = useState<number>(2);
  const [minify, setMinify] = useState(false);
  const [input, setInput] = useState("");
  const [result, setResult] = useState<StructuredResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!input.trim()) {
      setError("Paste JSON, YAML, or TOML input before converting.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = await formatStructured({
        input,
        input_format: inputFormat,
        output_format: outputFormat,
        indent,
        minify: outputFormat === "json" ? minify : false,
      });
      setResult(data);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to parse or convert input."
      );
      setResult(null);
    } finally {
      setLoading(false);
    }
  }

  function handleSwap() {
    if (!result) return;
    setInput(result.output);
    const prevIn = inputFormat;
    setInputFormat(outputFormat);
    setOutputFormat(prevIn);
    setResult(null);
    setError(null);
  }

  async function handleCopy() {
    if (!result) return;
    try {
      await navigator.clipboard.writeText(result.output);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  return (
    <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
      <div>
        <h2 className="text-base font-semibold">
          JSON / YAML / TOML Formatter &amp; Converter
        </h2>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Validate syntax with line errors, format or minify, and convert between config formats.
        </p>
      </div>

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-12">
        <div className="lg:col-span-3">
          <label
            htmlFor="struct-in-fmt"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Input format
          </label>
          <select
            id="struct-in-fmt"
            value={inputFormat}
            onChange={(e) => setInputFormat(e.target.value as StructuredFormat)}
            className="wb-input w-full"
          >
            {FORMAT_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </div>

        <div className="lg:col-span-3">
          <label
            htmlFor="struct-out-fmt"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Output format
          </label>
          <select
            id="struct-out-fmt"
            value={outputFormat}
            onChange={(e) => setOutputFormat(e.target.value as StructuredFormat)}
            className="wb-input w-full"
          >
            {FORMAT_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </div>

        <div className="lg:col-span-2">
          <label
            htmlFor="struct-indent"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Indent
          </label>
          <select
            id="struct-indent"
            value={indent}
            disabled={outputFormat !== "json" || minify}
            onChange={(e) => setIndent(Number.parseInt(e.target.value, 10))}
            className="wb-input w-full"
          >
            <option value={2}>2 spaces</option>
            <option value={4}>4 spaces</option>
          </select>
        </div>

        <div className="flex items-end lg:col-span-4">
          <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={minify}
              disabled={outputFormat !== "json"}
              onChange={(e) => setMinify(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent-primary)]"
            />
            <span>Minify JSON</span>
          </label>
        </div>
      </div>

      <div className="flex flex-wrap gap-2">
        <button type="submit" disabled={loading} className="wb-btn-primary">
          {loading ? "Converting..." : "Format / Convert"}
        </button>
        <button
          type="button"
          disabled={!result || loading}
          onClick={handleSwap}
          className="wb-btn-secondary"
        >
          Swap output to input
        </button>
        <button
          type="button"
          disabled={loading}
          onClick={() => {
            setInput("");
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

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <div className="min-w-0">
          <label
            htmlFor="struct-input"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Input
          </label>
          <textarea
            id="struct-input"
            rows={10}
            value={input}
            onChange={(e) => {
              setInput(e.target.value);
              if (error) setError(null);
            }}
            placeholder='{"service": "devbox", "port": 3000}'
            className="wb-input w-full font-mono text-sm"
          />
        </div>

        <div className="min-w-0 space-y-1">
          <div className="flex items-center justify-between gap-2">
            <label
              htmlFor="struct-output"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Output
            </label>
            {result && (
              <span
                className="font-mono text-xs tabular-nums"
                style={{ color: "var(--text-secondary)" }}
              >
                {result.input_bytes} B -&gt; {result.output_bytes} B
              </span>
            )}
          </div>
          <textarea
            id="struct-output"
            rows={10}
            readOnly
            value={result?.output ?? ""}
            placeholder="Formatted or converted output appears here."
            className="wb-input w-full font-mono text-sm"
          />
          <div className="pt-1">
            <button
              type="button"
              disabled={!result}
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
