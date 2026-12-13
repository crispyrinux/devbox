import { useMemo, useState, type ChangeEvent, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { computeFileHash, computeTextHash } from "../../lib/api";
import type { HashAlgorithm, HashResponse } from "../../lib/types";

const ALGORITHMS: Array<{ id: HashAlgorithm; label: string }> = [
  { id: "md5", label: "MD5" },
  { id: "sha256", label: "SHA-256" },
  { id: "sha512", label: "SHA-512" },
  { id: "blake3", label: "BLAKE3" },
];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function HashPanel() {
  const [sourceMode, setSourceMode] = useState<"text" | "file">("text");
  const [textInput, setTextInput] = useState("");
  const [hmacKey, setHmacKey] = useState("");
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [algorithms, setAlgorithms] = useState<HashAlgorithm[]>([
    "md5",
    "sha256",
    "sha512",
    "blake3",
  ]);
  const [compareDigest, setCompareDigest] = useState("");

  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<HashResponse | null>(null);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  function toggleAlgorithm(alg: HashAlgorithm) {
    setAlgorithms((prev) =>
      prev.includes(alg) ? prev.filter((item) => item !== alg) : [...prev, alg]
    );
  }

  function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0] ?? null;
    setSelectedFile(file);
    if (error) setError(null);
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (algorithms.length === 0) {
      setError("Select at least one hash algorithm.");
      return;
    }

    if (sourceMode === "file" && !selectedFile) {
      setError("Choose a file from your computer before hashing.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data =
        sourceMode === "text"
          ? await computeTextHash({
              input: textInput,
              algorithms,
              hmac_key: hmacKey || undefined,
            })
          : await computeFileHash(selectedFile as File, algorithms);
      setResult(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to compute hash.");
    } finally {
      setLoading(false);
    }
  }

  async function handleCopy(key: string, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedKey(key);
      window.setTimeout(() => {
        setCopiedKey((current) => (current === key ? null : current));
      }, 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  const compareMatch = useMemo(() => {
    const expected = compareDigest.trim();
    if (!expected || !result) return null;

    const expectedLower = expected.toLowerCase();
    for (const row of result.results) {
      if (row.hex.toLowerCase() === expectedLower) {
        return { matched: true, label: `${row.algorithm.toUpperCase()} (hex)` };
      }
      if (row.base64 === expected) {
        return {
          matched: true,
          label: `${row.algorithm.toUpperCase()} (base64)`,
        };
      }
    }
    return { matched: false, label: "Mismatch" };
  }, [compareDigest, result]);

  return (
    <div className="space-y-5">
      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold">Hash &amp; HMAC Digest</h2>
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              Compute MD5, SHA-256, SHA-512, BLAKE3, or streaming file checksums (up to 100 MiB).
            </p>
          </div>

          <div
            role="group"
            aria-label="Hash input mode"
            className="flex items-center gap-2"
          >
            <button
              type="button"
              onClick={() => {
                setSourceMode("text");
                setError(null);
              }}
              aria-pressed={sourceMode === "text"}
              className="min-h-[44px] rounded-[4px] border px-3 py-2 text-sm font-medium cursor-pointer"
              style={
                sourceMode === "text"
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
              Text / HMAC
            </button>
            <button
              type="button"
              onClick={() => {
                setSourceMode("file");
                setError(null);
              }}
              aria-pressed={sourceMode === "file"}
              className="min-h-[44px] rounded-[4px] border px-3 py-2 text-sm font-medium cursor-pointer"
              style={
                sourceMode === "file"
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
              File Checksum
            </button>
          </div>
        </div>

        <div>
          <span
            className="mb-2 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Algorithms
          </span>
          <div className="flex flex-wrap gap-2">
            {ALGORITHMS.map((alg) => {
              const checked = algorithms.includes(alg.id);
              return (
                <button
                  key={alg.id}
                  type="button"
                  role="checkbox"
                  aria-checked={checked}
                  onClick={() => toggleAlgorithm(alg.id)}
                  className="min-h-[44px] rounded-[4px] border px-3 py-2 font-mono text-xs font-medium cursor-pointer"
                  style={
                    checked
                      ? {
                          backgroundColor: "var(--bg-elevated)",
                          borderColor: "var(--accent-primary)",
                          color: "var(--accent-primary)",
                        }
                      : {
                          backgroundColor: "var(--bg-elevated)",
                          borderColor: "var(--border-default)",
                          color: "var(--text-secondary)",
                        }
                  }
                >
                  {checked ? `[x] ${alg.label}` : `[ ] ${alg.label}`}
                </button>
              );
            })}
          </div>
        </div>

        {sourceMode === "text" ? (
          <div className="space-y-3">
            <div>
              <label
                htmlFor="hash-text-input"
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Input text (UTF-8)
              </label>
              <textarea
                id="hash-text-input"
                rows={4}
                value={textInput}
                onChange={(e) => setTextInput(e.target.value)}
                placeholder="Paste raw text, webhook payload, or JSON body..."
                className="wb-input w-full font-mono text-sm"
              />
            </div>

            <div>
              <label
                htmlFor="hash-hmac-key"
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                HMAC secret key (optional)
              </label>
              <input
                id="hash-hmac-key"
                type="text"
                value={hmacKey}
                onChange={(e) => setHmacKey(e.target.value)}
                placeholder="Leave blank for standard digest"
                className="wb-input w-full font-mono text-sm"
              />
              {hmacKey.length > 0 && (
                <p
                  className="mt-1 text-xs"
                  style={{ color: "var(--text-secondary)" }}
                >
                  RFC 2104 HMAC uses MD5, SHA-256, and SHA-512. BLAKE3 is omitted while an HMAC key is set.
                </p>
              )}
            </div>
          </div>
        ) : (
          <div className="space-y-2">
            <label
              htmlFor="hash-file-input"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Local file (streamed directly without saving to temp disk)
            </label>
            <div
              className="rounded-[4px] border p-3.5 space-y-2"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-default)",
              }}
            >
              <input
                id="hash-file-input"
                type="file"
                onChange={handleFileChange}
                className="block w-full text-sm file:mr-3 file:min-h-[44px] file:rounded-[4px] file:border file:px-3 file:py-2 file:font-medium file:cursor-pointer"
              />
              {selectedFile ? (
                <p
                  className="font-mono text-xs tabular-nums"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Selected: {selectedFile.name} ({formatBytes(selectedFile.size)})
                </p>
              ) : (
                <p
                  className="text-xs"
                  style={{ color: "var(--text-secondary)" }}
                >
                  No file selected yet.
                </p>
              )}
            </div>
          </div>
        )}

        <div className="flex flex-wrap items-center gap-3">
          <button type="submit" disabled={loading} className="wb-btn-primary">
            {loading
              ? sourceMode === "file"
                ? "Hashing file..."
                : "Computing..."
              : sourceMode === "file"
                ? "Compute File Checksum"
                : "Compute Digest"}
          </button>
          <button
            type="button"
            disabled={loading}
            onClick={() => {
              setTextInput("");
              setHmacKey("");
              setSelectedFile(null);
              setCompareDigest("");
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
      </form>

      {!result && !loading && (
        <div
          className="wb-panel p-5 text-sm"
          style={{ color: "var(--text-secondary)" }}
        >
          Enter text (even empty string) or select a file, then compute digests to view hex and Base64 outputs.
        </div>
      )}

      {result && (
        <section aria-label="Computed digests" className="wb-panel p-4 sm:p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <StatusTag
                tone="accent"
                label={result.mode === "hmac" ? "HMAC" : "DIGEST"}
              />
              {result.filename && (
                <span className="font-mono text-xs break-all">
                  {result.filename}
                </span>
              )}
            </div>
            <span
              className="font-mono text-xs tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              {result.byte_len.toLocaleString()} bytes in {result.elapsed_us.toLocaleString()} us
            </span>
          </div>

          {/* Mobile cards */}
          <div className="space-y-3 md:hidden">
            {result.results.map((row) => (
              <div
                key={row.algorithm}
                className="rounded-[4px] border p-3 space-y-2"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="font-mono text-xs font-semibold uppercase">
                  {row.algorithm}
                </div>
                <div className="space-y-1">
                  <span
                    className="block text-xs"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Hex
                  </span>
                  <p className="break-all font-mono text-xs">{row.hex}</p>
                  <button
                    type="button"
                    onClick={() => handleCopy(`${row.algorithm}-hex`, row.hex)}
                    className="wb-btn-secondary text-xs"
                  >
                    {copiedKey === `${row.algorithm}-hex` ? "Copied" : "Copy hex"}
                  </button>
                </div>
                <div className="space-y-1 pt-1">
                  <span
                    className="block text-xs"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Base64
                  </span>
                  <p className="break-all font-mono text-xs">{row.base64}</p>
                  <button
                    type="button"
                    onClick={() =>
                      handleCopy(`${row.algorithm}-b64`, row.base64)
                    }
                    className="wb-btn-secondary text-xs"
                  >
                    {copiedKey === `${row.algorithm}-b64`
                      ? "Copied"
                      : "Copy base64"}
                  </button>
                </div>
              </div>
            ))}
          </div>

          {/* Desktop table */}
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
                  <th className="py-2 pr-4 font-medium">Algorithm</th>
                  <th className="py-2 pr-4 font-medium">Hex</th>
                  <th className="py-2 pr-4 font-medium">Base64</th>
                  <th className="py-2 font-medium">Actions</th>
                </tr>
              </thead>
              <tbody>
                {result.results.map((row) => (
                  <tr
                    key={row.algorithm}
                    className="border-b last:border-b-0"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <td className="py-3 pr-4 align-top font-mono text-xs font-semibold uppercase whitespace-nowrap">
                      {row.algorithm}
                    </td>
                    <td className="py-3 pr-4 align-top font-mono text-xs break-all">
                      {row.hex}
                    </td>
                    <td className="py-3 pr-4 align-top font-mono text-xs break-all">
                      {row.base64}
                    </td>
                    <td className="py-3 align-top whitespace-nowrap">
                      <div className="flex gap-2">
                        <button
                          type="button"
                          onClick={() =>
                            handleCopy(`${row.algorithm}-hex`, row.hex)
                          }
                          className="wb-btn-secondary text-xs"
                        >
                          {copiedKey === `${row.algorithm}-hex`
                            ? "Copied"
                            : "Copy hex"}
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            handleCopy(`${row.algorithm}-b64`, row.base64)
                          }
                          className="wb-btn-secondary text-xs"
                        >
                          {copiedKey === `${row.algorithm}-b64`
                            ? "Copied"
                            : "Copy b64"}
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div
            className="border-t pt-4 space-y-2"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <label
              htmlFor="checksum-compare"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Compare against expected checksum (hex or Base64)
            </label>
            <div className="flex flex-wrap items-center gap-3">
              <input
                id="checksum-compare"
                type="text"
                value={compareDigest}
                onChange={(e) => setCompareDigest(e.target.value)}
                placeholder="Paste SHA-256 / BLAKE3 / HMAC signature to verify..."
                className="wb-input min-w-0 flex-1 font-mono text-sm"
              />
              {compareMatch && (
                <StatusTag
                  tone={compareMatch.matched ? "ok" : "err"}
                  label={
                    compareMatch.matched
                      ? `[MATCH: ${compareMatch.label}]`
                      : "[MISMATCH]"
                  }
                />
              )}
            </div>
          </div>
        </section>
      )}
    </div>
  );
}
