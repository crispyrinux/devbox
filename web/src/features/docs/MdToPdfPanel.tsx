import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  cancelJob,
  enqueueMdToPdf,
  fetchDocsCapabilities,
  previewMdToPdf,
} from "../../lib/api";
import type {
  DocsCapabilities,
  JobRecord,
  MdPdfEngine,
  MdPdfTemplate,
  MdToPdfPreviewResponse,
} from "../../lib/types";

const MAX_MD_BYTES = 512 * 1024;

const TEMPLATES: Array<{ id: MdPdfTemplate; label: string; detail: string }> = [
  {
    id: "clean-report",
    label: "Clean Report",
    detail: "Sans-serif A4 layout with page footer numbering and crisp headings",
  },
  {
    id: "academic",
    label: "Academic",
    detail: "Serif body, justified paragraphs, numbered headings, centered header",
  },
  {
    id: "minimal-cv",
    label: "Minimal CV",
    detail: "Compact 1.5 cm margins with uppercase section dividers for resumes",
  },
];

const ENGINES: Array<{ id: MdPdfEngine; label: string; detail: string }> = [
  {
    id: "typst",
    label: "Typst (Fast)",
    detail: "Compiles DevBox Typst templates directly without LaTeX overhead",
  },
  {
    id: "pandoc",
    label: "Pandoc",
    detail: "Uses Pandoc Markdown AST (with Typst PDF engine when available)",
  },
];

const SAMPLE_MARKDOWN = `# Q3 Local Architecture Report

Compiled locally in **DevBox** with pure-Rust Typst preprocessing and sandboxed CLI execution.

## Summary Metrics

| Component | Engine | Latency |
| --- | --- | --- |
| Typst Renderer | Pure Rust + typst | 18 ms |
| Token Validator | lopdf | 6 ms |

## Key Engineering Guardrails

- Zero shell string interpolation via separate command arguments
- Built-in template allowlist preventing arbitrary file includes
- Deterministic escaping for headings, links, tables, and inline code like \`sha256_file\`

> Local-first tools keep private documents off external servers.

\`\`\`rust
pub fn compile_note() -> &'static str {
    "Safe, fast, reproducible PDF generation."
}
\`\`\`
`;

export function MdToPdfPanel() {
  const sseRef = useRef<EventSource | null>(null);

  const [caps, setCaps] = useState<DocsCapabilities | null>(null);
  const [loadingCaps, setLoadingCaps] = useState<boolean>(true);
  const [template, setTemplate] = useState<MdPdfTemplate>("clean-report");
  const [engine, setEngine] = useState<MdPdfEngine>("typst");
  const [title, setTitle] = useState<string>("DevBox Architecture Note");
  const [author, setAuthor] = useState<string>("");
  const [markdown, setMarkdown] = useState<string>("");

  const [preview, setPreview] = useState<MdToPdfPreviewResponse | null>(null);
  const [previewing, setPreviewing] = useState<boolean>(false);
  const [submitting, setSubmitting] = useState<boolean>(false);
  const [cancelling, setCancelling] = useState<boolean>(false);
  const [activeJob, setActiveJob] = useState<JobRecord | null>(null);
  const [showInlinePdf, setShowInlinePdf] = useState<boolean>(false);
  const [copiedCmd, setCopiedCmd] = useState<boolean>(false);
  const [copiedTypst, setCopiedTypst] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const loadCapabilities = useCallback(async () => {
    setLoadingCaps(true);
    try {
      const next = await fetchDocsCapabilities();
      setCaps(next);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to inspect Typst and Pandoc availability."
      );
    } finally {
      setLoadingCaps(false);
    }
  }, []);

  useEffect(() => {
    void loadCapabilities();
  }, [loadCapabilities]);

  useEffect(() => {
    const jobId = activeJob?.id;
    const isTerminal =
      activeJob?.status === "completed" ||
      activeJob?.status === "failed" ||
      activeJob?.status === "cancelled";

    if (!jobId || isTerminal) {
      if (sseRef.current) {
        sseRef.current.close();
        sseRef.current = null;
      }
      return;
    }

    if (sseRef.current) {
      sseRef.current.close();
    }

    const source = new EventSource(`/api/jobs/${jobId}/events`);
    sseRef.current = source;

    source.addEventListener("progress", (evt) => {
      try {
        const parsed = JSON.parse((evt as MessageEvent<string>).data) as JobRecord;
        setActiveJob(parsed);
        if (
          parsed.status === "completed" ||
          parsed.status === "failed" ||
          parsed.status === "cancelled"
        ) {
          source.close();
          sseRef.current = null;
        }
      } catch {
        // Ignore malformed SSE payload
      }
    });

    source.onerror = () => {
      source.close();
      sseRef.current = null;
    };

    return () => {
      source.close();
      sseRef.current = null;
    };
  }, [activeJob?.id, activeJob?.status]);

  async function handleCopyInstallCmd() {
    if (!caps?.install_hint) return;
    try {
      await navigator.clipboard.writeText(caps.install_hint);
      setCopiedCmd(true);
      setTimeout(() => setCopiedCmd(false), 1600);
    } catch {
      setError("Clipboard permission denied. Copy the install command manually.");
    }
  }

  async function handleCopyTypst() {
    if (!preview?.typst_source) return;
    try {
      await navigator.clipboard.writeText(preview.typst_source);
      setCopiedTypst(true);
      setTimeout(() => setCopiedTypst(false), 1600);
    } catch {
      setError("Clipboard permission denied. Copy the Typst source manually.");
    }
  }

  async function handlePreviewTypst() {
    setError(null);
    if (!markdown.trim()) {
      setError("Enter Markdown content before generating a Typst preview.");
      return;
    }
    setPreviewing(true);
    try {
      const next = await previewMdToPdf({
        markdown,
        title: title.trim() || undefined,
        author: author.trim() || undefined,
        template,
        engine,
      });
      setPreview(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to render Typst preview.");
    } finally {
      setPreviewing(false);
    }
  }

  async function handleCompile(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setShowInlinePdf(false);

    if (!markdown.trim()) {
      setError("Enter Markdown content before compiling a PDF.");
      return;
    }

    const byteCount = new TextEncoder().encode(markdown).length;
    if (byteCount > MAX_MD_BYTES) {
      setError("Markdown payload exceeds the 512 KiB limit.");
      return;
    }

    setSubmitting(true);
    try {
      const job = await enqueueMdToPdf({
        markdown,
        title: title.trim() || undefined,
        author: author.trim() || undefined,
        template,
        engine,
      });
      setActiveJob(job);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to start Markdown to PDF job.");
    } finally {
      setSubmitting(false);
    }
  }

  async function handleCancel() {
    if (!activeJob) return;
    setCancelling(true);
    try {
      const updated = await cancelJob(activeJob.id);
      setActiveJob(updated);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to cancel job.");
    } finally {
      setCancelling(false);
    }
  }

  const byteCount = new TextEncoder().encode(markdown).length;
  const missingPdfEngine = Boolean(caps && (!caps.typst_available || !caps.pandoc_available));

  return (
    <div className="space-y-5">
      <section className="wb-panel p-4 sm:p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2">
            {loadingCaps ? (
              <StatusTag tone="neutral" label="CHECKING..." />
            ) : (
              <>
                <StatusTag
                  tone={caps?.typst_available ? "ok" : "err"}
                  label={caps?.typst_available ? "TYPST AVAILABLE" : "TYPST MISSING"}
                />
                <StatusTag
                  tone={caps?.pandoc_available ? "ok" : "err"}
                  label={caps?.pandoc_available ? "PANDOC AVAILABLE" : "PANDOC MISSING"}
                />
              </>
            )}
          </div>

          <button
            type="button"
            onClick={() => void loadCapabilities()}
            disabled={loadingCaps}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            {loadingCaps ? "Checking..." : "Re-check Tools"}
          </button>
        </div>

        {missingPdfEngine && caps && (
          <div
            className="rounded-[4px] border p-3.5 flex flex-wrap items-center justify-between gap-3"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-default)",
            }}
          >
            <div className="space-y-1 min-w-0">
              <p className="text-xs font-medium" style={{ color: "var(--text-primary)" }}>
                Install Typst or Pandoc via Windows winget to compile PDFs (Typst source preview still works without CLIs):
              </p>
              <code className="block font-mono text-xs break-all" style={{ color: "var(--text-secondary)" }}>
                {caps.install_hint}
              </code>
            </div>
            <button
              type="button"
              onClick={() => void handleCopyInstallCmd()}
              className="wb-btn-secondary text-xs min-h-[44px]"
            >
              {copiedCmd ? "Copied" : "Copy Command"}
            </button>
          </div>
        )}
      </section>

      <form onSubmit={handleCompile} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div className="space-y-2">
          <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            Built-in template (allowlisted)
          </span>
          <div className="grid grid-cols-1 gap-2 md:grid-cols-3" role="group" aria-label="PDF template">
            {TEMPLATES.map((item) => {
              const active = template === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setTemplate(item.id)}
                  aria-pressed={active}
                  className="min-h-[44px] rounded-[4px] border px-3.5 py-2.5 text-left cursor-pointer"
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
                  <div className="text-sm font-semibold">{item.label}</div>
                  <div className="text-xs opacity-85">{item.detail}</div>
                </button>
              );
            })}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div className="space-y-2">
            <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Compilation engine
            </span>
            <div className="grid grid-cols-2 gap-2" role="group" aria-label="Compilation engine">
              {ENGINES.map((item) => {
                const active = engine === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setEngine(item.id)}
                    aria-pressed={active}
                    className="min-h-[44px] rounded-[4px] border px-3 py-2 text-left cursor-pointer"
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
                    <div className="text-sm font-semibold">{item.label}</div>
                    <div className="text-xs opacity-85">{item.detail}</div>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <label
                htmlFor="md-pdf-title"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Document title (optional)
              </label>
              <input
                id="md-pdf-title"
                type="text"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                maxLength={160}
                placeholder="Quarterly Architecture Note"
                className="wb-input w-full min-h-[44px]"
              />
            </div>

            <div className="space-y-1.5">
              <label
                htmlFor="md-pdf-author"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Author (optional)
              </label>
              <input
                id="md-pdf-author"
                type="text"
                value={author}
                onChange={(e) => setAuthor(e.target.value)}
                maxLength={160}
                placeholder="Your name"
                className="wb-input w-full min-h-[44px]"
              />
            </div>
          </div>
        </div>

        <div className="space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <label
              htmlFor="md-pdf-source"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Markdown source
            </label>
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                {(byteCount / 1024).toFixed(1)} / 512.0 KB
              </span>
              <button
                type="button"
                onClick={() => {
                  setMarkdown(SAMPLE_MARKDOWN);
                  setError(null);
                }}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Load Sample
              </button>
              <button
                type="button"
                onClick={() => {
                  setMarkdown("");
                  setPreview(null);
                  setError(null);
                }}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Clear
              </button>
            </div>
          </div>

          <textarea
            id="md-pdf-source"
            rows={12}
            value={markdown}
            onChange={(e) => setMarkdown(e.target.value)}
            placeholder="# Report Title&#10;&#10;Write Markdown headings, lists, code fences, and pipe tables here..."
            className="wb-input w-full font-mono text-sm leading-relaxed"
          />
        </div>

        <div className="flex flex-wrap items-center justify-end gap-2">
          <button
            type="button"
            disabled={previewing}
            onClick={() => void handlePreviewTypst()}
            className="wb-btn-secondary min-h-[44px]"
          >
            {previewing ? "Rendering Typst..." : "Preview Typst Source"}
          </button>
          <button
            type="submit"
            disabled={submitting}
            className="wb-btn-primary min-h-[44px]"
          >
            {submitting ? "Enqueuing..." : "Compile PDF Job"}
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

      {preview && (
        <section className="wb-panel p-4 sm:p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-0.5 min-w-0">
              <h2 className="text-sm font-semibold">Generated Typst Source Preview</h2>
              <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                Target: {preview.suggested_filename} | Template: {preview.template} | Input: {preview.byte_length} bytes
              </p>
            </div>
            <button
              type="button"
              onClick={() => void handleCopyTypst()}
              className="wb-btn-secondary text-xs min-h-[44px]"
            >
              {copiedTypst ? "Copied Typst" : "Copy Typst"}
            </button>
          </div>
          <pre
            className="max-h-72 overflow-auto rounded-[4px] border p-3 font-mono text-xs leading-relaxed"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          >
            {preview.typst_source}
          </pre>
        </section>
      )}

      {!activeJob ? (
        <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          No Markdown compilation job queued yet. Paste Markdown or load the sample above, inspect the generated Typst markup, or compile a styled PDF.
        </section>
      ) : (
        <section className="wb-panel p-4 sm:p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-1 min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-semibold">{activeJob.title}</h2>
                <StatusTag
                  tone={
                    activeJob.status === "completed"
                      ? "ok"
                      : activeJob.status === "failed"
                        ? "err"
                        : activeJob.status === "running"
                          ? "accent"
                          : "neutral"
                  }
                  label={activeJob.status.toUpperCase()}
                />
              </div>
              <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                {activeJob.stage_message} ({activeJob.progress_pct}%)
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {(activeJob.status === "queued" || activeJob.status === "running") && (
                <button
                  type="button"
                  disabled={cancelling}
                  onClick={() => void handleCancel()}
                  className="wb-btn-secondary text-xs min-h-[44px]"
                >
                  {cancelling ? "Cancelling..." : "Cancel Job"}
                </button>
              )}
              {activeJob.status === "completed" && activeJob.has_output && (
                <>
                  <button
                    type="button"
                    onClick={() => setShowInlinePdf((prev) => !prev)}
                    className="wb-btn-secondary text-xs min-h-[44px]"
                  >
                    {showInlinePdf ? "Hide PDF Preview" : "Preview PDF"}
                  </button>
                  <a
                    href={`/api/jobs/${activeJob.id}/download`}
                    download={activeJob.output_filename ?? "document.pdf"}
                    className="wb-btn-primary inline-flex items-center text-xs min-h-[44px] no-underline"
                  >
                    Download {activeJob.output_filename ?? "document.pdf"}
                  </a>
                </>
              )}
            </div>
          </div>

          <div
            className="h-2 w-full overflow-hidden rounded-[2px] border"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div
              className="h-full"
              style={{
                width: `${Math.min(100, Math.max(0, activeJob.progress_pct))}%`,
                backgroundColor:
                  activeJob.status === "failed"
                    ? "var(--status-err)"
                    : activeJob.status === "completed"
                      ? "var(--status-ok)"
                      : "var(--accent-primary)",
              }}
            />
          </div>

          {activeJob.error_message && (
            <p className="font-mono text-xs" style={{ color: "var(--status-err)" }}>
              {activeJob.error_message}
            </p>
          )}

          {showInlinePdf && activeJob.status === "completed" && activeJob.has_output && (
            <div
              className="rounded-[4px] border overflow-hidden"
              style={{ borderColor: "var(--border-default)" }}
            >
              <iframe
                title={activeJob.output_filename ?? "Compiled PDF Preview"}
                src={`/api/jobs/${activeJob.id}/download?inline=true`}
                className="w-full h-[540px]"
              />
            </div>
          )}
        </section>
      )}
    </div>
  );
}
