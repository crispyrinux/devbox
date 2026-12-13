import { useState, type FormEvent } from "react";
import { transformEncoding } from "../../lib/api";
import type { CodecKind, EncodeResponse, TransformMode } from "../../lib/types";

const CODEC_OPTIONS: Array<{ value: CodecKind; label: string }> = [
  { value: "base64", label: "Base64 (Standard)" },
  { value: "base64url", label: "Base64URL (No padding)" },
  { value: "hex", label: "Hexadecimal" },
  { value: "url", label: "URL Percent-Encode (RFC 3986)" },
];

export function EncodePanel() {
  const [codec, setCodec] = useState<CodecKind>("base64");
  const [mode, setMode] = useState<TransformMode>("encode");
  const [input, setInput] = useState("");
  const [result, setResult] = useState<EncodeResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  async function runTransform(nextMode: TransformMode, nextCodec: CodecKind, nextInput: string) {
    setLoading(true);
    setError(null);
    try {
      const data = await transformEncoding({
        mode: nextMode,
        codec: nextCodec,
        input: nextInput,
      });
      setResult(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Transform failed.");
    } finally {
      setLoading(false);
    }
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void runTransform(mode, codec, input);
  }

  function handleSwap() {
    if (!result) return;
    const nextMode: TransformMode = mode === "encode" ? "decode" : "encode";
    setInput(result.output);
    setMode(nextMode);
    void runTransform(nextMode, codec, result.output);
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
    <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-base font-semibold">Encoding &amp; Decoding</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Convert UTF-8 strings between Base64, Base64URL, Hex, and URL percent encoding.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setMode("encode")}
            aria-pressed={mode === "encode"}
            className="min-h-[44px] rounded-[4px] border px-3 py-2 text-sm font-medium cursor-pointer"
            style={
              mode === "encode"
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
            Encode
          </button>
          <button
            type="button"
            onClick={() => setMode("decode")}
            aria-pressed={mode === "decode"}
            className="min-h-[44px] rounded-[4px] border px-3 py-2 text-sm font-medium cursor-pointer"
            style={
              mode === "decode"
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
            Decode
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
        <div className="md:col-span-6">
          <label
            htmlFor="encode-codec"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Codec
          </label>
          <select
            id="encode-codec"
            value={codec}
            onChange={(e) => setCodec(e.target.value as CodecKind)}
            className="wb-input w-full"
          >
            {CODEC_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </div>

        <div className="flex flex-wrap items-end gap-2 md:col-span-6">
          <button type="submit" disabled={loading} className="wb-btn-primary">
            {loading
              ? "Converting..."
              : mode === "encode"
                ? "Encode Input"
                : "Decode Input"}
          </button>
          <button
            type="button"
            disabled={!result || loading}
            onClick={handleSwap}
            className="wb-btn-secondary"
          >
            Swap output to input
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <div>
          <label
            htmlFor="encode-input"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Input
          </label>
          <textarea
            id="encode-input"
            rows={6}
            value={input}
            onChange={(e) => {
              setInput(e.target.value);
              if (error) setError(null);
            }}
            placeholder={
              mode === "encode"
                ? "Paste text to encode..."
                : "Paste encoded payload to decode..."
            }
            className="wb-input w-full font-mono text-sm"
          />
        </div>

        <div className="space-y-1">
          <div className="flex items-center justify-between gap-2">
            <label
              htmlFor="encode-output"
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
            id="encode-output"
            rows={6}
            readOnly
            value={result?.output ?? ""}
            placeholder="Converted output will appear here."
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
    </form>
  );
}
