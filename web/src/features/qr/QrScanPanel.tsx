import { useState, type ChangeEvent, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { scanQrImage } from "../../lib/api";
import type { QrScanResponse } from "../../lib/types";

function isSafeHttpUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw.trim());
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function QrScanPanel() {
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<QrScanResponse | null>(null);
  const [copiedIdx, setCopiedIdx] = useState<number | null>(null);

  function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0] ?? null;
    setSelectedFile(file);
    if (error) setError(null);
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!selectedFile) {
      setError("Choose a PNG, JPEG, or WebP image before scanning.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = await scanQrImage(selectedFile);
      setResult(data);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to scan uploaded image."
      );
      setResult(null);
    } finally {
      setLoading(false);
    }
  }

  async function handleCopy(index: number, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedIdx(index);
      window.setTimeout(() => {
        setCopiedIdx((current) => (current === index ? null : current));
      }, 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  return (
    <div className="space-y-5">
      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div>
          <h2 className="text-base font-semibold">Scan QR Code from Image</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Upload a PNG, JPEG, or WebP image (up to 10 MiB). Magic bytes are verified and temp files are removed immediately after decoding.
          </p>
        </div>

        <div
          className="rounded-[4px] border p-3.5 space-y-2"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-default)",
          }}
        >
          <label
            htmlFor="qr-scan-file"
            className="block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            QR image file
          </label>
          <input
            id="qr-scan-file"
            type="file"
            accept="image/png,image/jpeg,image/webp"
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
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              No image selected yet.
            </p>
          )}
        </div>

        <div className="flex flex-wrap gap-2">
          <button type="submit" disabled={loading} className="wb-btn-primary">
            {loading ? "Scanning..." : "Scan Image"}
          </button>
          <button
            type="button"
            disabled={loading}
            onClick={() => {
              setSelectedFile(null);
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
          Select an image containing a QR code and press Scan Image to inspect its decoded payload.
        </div>
      )}

      {result && (
        <section aria-label="QR scan results" className="wb-panel p-4 sm:p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <StatusTag
                tone={result.results.length > 0 ? "ok" : "neutral"}
                label={
                  result.results.length > 0
                    ? `[DECODED: ${result.results.length}]`
                    : "[NO QR FOUND]"
                }
              />
              <span className="font-mono text-xs break-all">
                {result.filename}
              </span>
            </div>
            <span
              className="font-mono text-xs tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              {result.detected_mime} ({formatBytes(result.byte_len)})
            </span>
          </div>

          {result.results.length === 0 ? (
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              No QR code detected in this image.
            </p>
          ) : (
            <ul className="space-y-2.5">
              {result.results.map((payload, idx) => (
                <li
                  key={`${payload}-${idx}`}
                  className="rounded-[4px] border p-3 space-y-2"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <p className="break-all font-mono text-sm">{payload}</p>
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      onClick={() => handleCopy(idx, payload)}
                      className="wb-btn-secondary text-xs"
                    >
                      {copiedIdx === idx ? "Copied" : "Copy payload"}
                    </button>
                    {isSafeHttpUrl(payload) && (
                      <a
                        href={payload.trim()}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="wb-btn-secondary inline-flex items-center text-xs"
                      >
                        Open link
                      </a>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </div>
  );
}
