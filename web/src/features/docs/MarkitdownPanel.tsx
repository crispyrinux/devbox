import { useEffect, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { convertMarkitdownFiles, fetchDocsCapabilities } from "../../lib/api";
import type {
  DocsCapabilities,
  MarkitdownBatchResponse,
  MarkitdownEngine,
} from "../../lib/types";

const DEMO_HTML_CONTENT = `<!doctype html>
<html>
  <head>
    <title>DevBox Pure-Rust Conversion Demo</title>
    <style>body { font-family: sans-serif; }</style>
    <script>console.log("stripped safely");</script>
  </head>
  <body>
    <h1>DevBox Pure-Rust markitdown-rs</h1>
    <p>Converted in-process with <strong>zero Python runtime</strong> and <em>rayon</em> parallel batch execution.</p>
    <h2>Supported Document Formats</h2>
    <ul>
      <li>HTML pages via <code>htmd</code></li>
      <li>Excel workbooks (.xlsx / .xls) via <code>calamine</code></li>
      <li>Word documents (.docx) via <code>zip</code> + <code>quick-xml</code></li>
      <li>PDF text layers via <code>lopdf</code> + optional AI cleanup</li>
      <li>Batch ZIP archives up to 200 files</li>
    </ul>
  </body>
</html>`;

export function MarkitdownPanel() {
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const [selectedFiles, setSelectedFiles] = useState<File[]>([]);
  const [engine, setEngine] = useState<MarkitdownEngine>("rust");
  const [caps, setCaps] = useState<DocsCapabilities | null>(null);
  const [useAiPdfCleanup, setUseAiPdfCleanup] = useState<boolean>(false);
  const [converting, setConverting] = useState<boolean>(false);
  const [result, setResult] = useState<MarkitdownBatchResponse | null>(null);
  const [selectedIdx, setSelectedIdx] = useState<number>(0);
  const [copiedMd, setCopiedMd] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    fetchDocsCapabilities()
      .then((res) => {
        if (active) setCaps(res);
      })
      .catch(() => {
        // Non-fatal capability probe
      });
    return () => {
      active = false;
    };
  }, []);

  function handleLoadDemoHtml() {
    const demoFile = new File([DEMO_HTML_CONTENT], "devbox-demo.html", {
      type: "text/html",
    });
    setSelectedFiles([demoFile]);
    setError(null);
  }

  function handleClear() {
    setSelectedFiles([]);
    setResult(null);
    setSelectedIdx(0);
    setError(null);
    if (fileInputRef.current) {
      fileInputRef.current.value = "";
    }
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError(null);

    if (selectedFiles.length === 0) {
      setError("Select one or more HTML, Excel, DOCX, PDF, CSV, text, or ZIP files first.");
      return;
    }

    setConverting(true);
    try {
      const next = await convertMarkitdownFiles(selectedFiles, useAiPdfCleanup, engine);
      setResult(next);
      setSelectedIdx(0);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to convert documents to Markdown."
      );
    } finally {
      setConverting(false);
    }
  }

  async function handleCopyMarkdown(text: string) {
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      setCopiedMd(true);
      setTimeout(() => setCopiedMd(false), 1600);
    } catch {
      setError("Clipboard permission denied. Copy the Markdown manually.");
    }
  }

  const activeItem = result?.items[selectedIdx] ?? null;
  const totalSelectedBytes = selectedFiles.reduce((sum, f) => sum + f.size, 0);

  return (
    <div className="space-y-5">
      <section className="wb-panel p-4 sm:p-5 space-y-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <StatusTag tone="ok" label="PURE RUST + RAYON" />
          <StatusTag
            tone={caps?.markitdown_python_available ? "ok" : "neutral"}
            label={
              caps?.markitdown_python_available
                ? `PYTHON CLI: ${caps.markitdown_python_version ?? "READY"}`
                : "PYTHON CLI: NOT CONFIGURED"
            }
          />
          <StatusTag tone="neutral" label="HTML" />
          <StatusTag tone="neutral" label="XLSX / XLS" />
          <StatusTag tone="neutral" label="DOCX" />
          <StatusTag tone="neutral" label="PPTX" />
          <StatusTag tone="neutral" label="PDF" />
          <StatusTag tone="neutral" label="CSV" />
          <StatusTag tone="neutral" label="ZIP BATCH" />
        </div>
        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
          Use Pure Rust (markitdown-rs) for fast in-process parallel batches, or switch to your local Python markitdown CLI (configured in System &amp; Tools) for extra formats such as PPTX.
        </p>

        <div className="flex flex-wrap gap-2 pt-1">
          <button
            type="button"
            onClick={() => setEngine("rust")}
            className="min-h-[44px] rounded-[4px] border px-3 py-2 text-xs font-mono cursor-pointer"
            style={
              engine === "rust"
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
            Engine: Pure Rust (markitdown-rs)
          </button>
          <button
            type="button"
            onClick={() => setEngine("python")}
            className="min-h-[44px] rounded-[4px] border px-3 py-2 text-xs font-mono cursor-pointer"
            style={
              engine === "python"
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
            Engine: Python CLI (markitdown)
          </button>
        </div>
      </section>

      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div className="space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <label
              htmlFor="markitdown-files"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Documents or .zip batch archive
            </label>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={handleLoadDemoHtml}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Load Demo HTML
              </button>
              <button
                type="button"
                onClick={handleClear}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Clear
              </button>
            </div>
          </div>

          <input
            ref={fileInputRef}
            id="markitdown-files"
            type="file"
            multiple
            accept=".html,.htm,.xlsx,.xls,.docx,.pptx,.pdf,.csv,.txt,.md,.zip"
            onChange={(e) => {
              const list = e.target.files ? Array.from(e.target.files) : [];
              setSelectedFiles(list);
              setError(null);
            }}
            className="block w-full text-sm file:mr-3 file:min-h-[44px] file:rounded-[4px] file:border file:px-3 file:py-2 file:font-medium file:cursor-pointer"
          />

          {selectedFiles.length > 0 && (
            <div
              className="rounded-[4px] border p-3 space-y-1"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                Selected {selectedFiles.length} file(s) ({(totalSelectedBytes / 1024).toFixed(1)} KB total)
              </p>
              <div className="flex flex-wrap gap-1.5">
                {selectedFiles.slice(0, 8).map((f, i) => (
                  <span key={`${f.name}-${i}`} className="wb-chip font-mono text-xs">
                    {f.name}
                  </span>
                ))}
                {selectedFiles.length > 8 && (
                  <span className="wb-chip font-mono text-xs">
                    +{selectedFiles.length - 8} more
                  </span>
                )}
              </div>
            </div>
          )}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={useAiPdfCleanup}
              onChange={(e) => setUseAiPdfCleanup(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent-primary)]"
            />
            <span>Optional AI Markdown cleanup for extracted PDFs (uses #ai backend if enabled)</span>
          </label>

          <button
            type="submit"
            disabled={converting}
            className="wb-btn-primary min-h-[44px]"
          >
            {converting ? "Converting..." : "Convert to Markdown"}
          </button>
        </div>

        {error && (
          <div
            role="alert"
            className="rounded-[4px] border px-3 py-2.5 text-sm"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--status-err)",
              color: "var(--status-err)",
            }}
          >
            {error}
          </div>
        )}
      </form>

      {!result ? (
        <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          No Markdown output yet. Select files or click Load Demo HTML above to run parallel pure-Rust conversion.
        </section>
      ) : (
        <section className="wb-panel p-4 sm:p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-1 min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-semibold">Conversion Results</h2>
                <StatusTag
                  tone={result.failed === 0 ? "ok" : "err"}
                  label={`${result.succeeded} / ${result.total} SUCCEEDED`}
                />
                <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                  {result.duration_ms} ms
                </span>
              </div>
              {result.ai_warning && (
                <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                  {result.ai_warning}
                </p>
              )}
            </div>

            {result.download_url && result.download_filename && (
              <a
                href={result.download_url}
                download={result.download_filename}
                className="wb-btn-primary inline-flex items-center text-xs min-h-[44px] no-underline"
              >
                Download {result.download_filename}
              </a>
            )}
          </div>

          {result.items.length > 1 && (
            <div className="flex flex-wrap gap-2" role="tablist" aria-label="Converted files">
              {result.items.map((item, idx) => {
                const active = idx === selectedIdx;
                return (
                  <button
                    key={`${item.filename}-${idx}`}
                    type="button"
                    role="tab"
                    aria-selected={active}
                    onClick={() => setSelectedIdx(idx)}
                    className="min-h-[44px] rounded-[4px] border px-3 text-xs font-mono cursor-pointer"
                    style={
                      active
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
                    {item.filename} {item.ok ? "" : "(failed)"}
                  </button>
                );
              })}
            </div>
          )}

          {activeItem && (
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-mono text-sm font-semibold">{activeItem.filename}</span>
                  {activeItem.format && (
                    <StatusTag tone="accent" label={activeItem.format.toUpperCase()} />
                  )}
                  {activeItem.ai_refined && <StatusTag tone="ok" label="AI CLEANED" />}
                  {activeItem.low_text_pdf && <StatusTag tone="err" label="LOW TEXT PDF" />}
                  <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                    {activeItem.char_count.toLocaleString()} chars
                  </span>
                </div>

                {activeItem.ok && (
                  <button
                    type="button"
                    onClick={() => void handleCopyMarkdown(activeItem.markdown_preview)}
                    className="wb-btn-secondary text-xs min-h-[44px]"
                  >
                    {copiedMd ? "Copied Markdown" : "Copy Markdown"}
                  </button>
                )}
              </div>

              {activeItem.warnings.length > 0 && (
                <div
                  className="rounded-[4px] border px-3 py-2 text-xs space-y-1"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-default)",
                    color: "var(--text-secondary)",
                  }}
                >
                  {activeItem.warnings.map((w, i) => (
                    <p key={i}>{w}</p>
                  ))}
                </div>
              )}

              {activeItem.error ? (
                <div
                  role="alert"
                  className="rounded-[4px] border px-3 py-2 text-sm"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--status-err)",
                    color: "var(--status-err)",
                  }}
                >
                  {activeItem.error}
                </div>
              ) : (
                <pre
                  className="max-h-96 overflow-auto whitespace-pre-wrap rounded-[4px] border p-3.5 font-mono text-xs leading-relaxed"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-primary)",
                  }}
                >
                  {activeItem.markdown_preview || "(Empty Markdown output)"}
                </pre>
              )}

              {activeItem.truncated_preview && (
                <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                  Preview truncated at 24,000 characters. Use the Download button above for the complete file.
                </p>
              )}
            </div>
          )}
        </section>
      )}
    </div>
  );
}
