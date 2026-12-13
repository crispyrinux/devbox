import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  cancelJob,
  enqueueDocxToPdf,
  enqueuePdfToDocx,
  fetchDocsCapabilities,
  fetchDocValidationReport,
} from "../../lib/api";
import type {
  AiStructureOutput,
  DocsCapabilities,
  JobRecord,
  StructureValidationReport,
} from "../../lib/types";

type DocDirection = "pdf-layout" | "pdf-ai" | "docx-pdf";

const DIRECTIONS: Array<{ id: DocDirection; label: string; detail: string }> = [
  {
    id: "pdf-layout",
    label: "PDF -> DOCX (Layout)",
    detail: "Preserves page layout cleanly via headless LibreOffice soffice",
  },
  {
    id: "pdf-ai",
    label: "PDF -> DOCX / MD (AI Structure)",
    detail: "Structures tables & headings via opt-in AI + token fidelity report",
  },
  {
    id: "docx-pdf",
    label: "DOCX -> PDF",
    detail: "Converts Word documents cleanly via headless LibreOffice soffice",
  },
];

export function PdfDocxPanel() {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const sseRef = useRef<EventSource | null>(null);

  const [caps, setCaps] = useState<DocsCapabilities | null>(null);
  const [loadingCaps, setLoadingCaps] = useState<boolean>(true);
  const [direction, setDirection] = useState<DocDirection>("pdf-layout");
  const [aiOutputFormat, setAiOutputFormat] = useState<AiStructureOutput>("docx");
  const [selectedFile, setSelectedFile] = useState<File | null>(null);

  const [activeJob, setActiveJob] = useState<JobRecord | null>(null);
  const [report, setReport] = useState<StructureValidationReport | null>(null);
  const [submitting, setSubmitting] = useState<boolean>(false);
  const [cancelling, setCancelling] = useState<boolean>(false);
  const [copiedCmd, setCopiedCmd] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const loadCapabilities = useCallback(async () => {
    setLoadingCaps(true);
    try {
      const next = await fetchDocsCapabilities();
      setCaps(next);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to inspect document conversion tools."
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
      if (
        jobId &&
        activeJob?.status === "completed" &&
        activeJob.kind === "pdf_to_docx_ai"
      ) {
        void fetchDocValidationReport(jobId)
          .then(setReport)
          .catch(() => setReport(null));
      }
      return;
    }

    if (sseRef.current) {
      sseRef.current.close();
    }

    const source = new EventSource(`/api/jobs/${jobId}/events`);
    source.addEventListener("progress", (evt: MessageEvent<string>) => {
      try {
        const nextJob = JSON.parse(evt.data) as JobRecord;
        setActiveJob(nextJob);
        if (
          nextJob.status === "completed" ||
          nextJob.status === "failed" ||
          nextJob.status === "cancelled"
        ) {
          source.close();
          sseRef.current = null;
        }
      } catch {
        // Ignore malformed SSE payload chunk.
      }
    });
    source.onerror = () => {
      source.close();
      sseRef.current = null;
    };
    sseRef.current = source;

    return () => {
      source.close();
      sseRef.current = null;
    };
  }, [activeJob?.id, activeJob?.kind, activeJob?.status]);

  function handleSelectDirection(next: DocDirection) {
    setDirection(next);
    setSelectedFile(null);
    setError(null);
    if (fileInputRef.current) {
      fileInputRef.current.value = "";
    }
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!selectedFile) {
      setError(
        direction === "docx-pdf"
          ? "Choose a .docx file before starting conversion."
          : "Choose a .pdf file before starting conversion."
      );
      return;
    }

    setSubmitting(true);
    setError(null);
    setReport(null);
    try {
      let job: JobRecord;
      if (direction === "docx-pdf") {
        job = await enqueueDocxToPdf(selectedFile);
      } else {
        job = await enqueuePdfToDocx(selectedFile, {
          mode: direction === "pdf-ai" ? "ai_structure" : "layout",
          outputFormat: aiOutputFormat,
        });
      }
      setActiveJob(job);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to enqueue document job."
      );
    } finally {
      setSubmitting(false);
    }
  }

  async function handleCancel() {
    if (!activeJob) return;
    setCancelling(true);
    setError(null);
    try {
      const updated = await cancelJob(activeJob.id);
      setActiveJob(updated);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to cancel job.");
    } finally {
      setCancelling(false);
    }
  }

  async function handleCopyInstallCmd() {
    if (!caps) return;
    try {
      await navigator.clipboard.writeText(caps.install_hint);
      setCopiedCmd(true);
      window.setTimeout(() => setCopiedCmd(false), 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  const missingCli =
    caps !== null &&
    (!caps.soffice_available || !caps.pandoc_available || !caps.typst_available);

  return (
    <div className="space-y-4">
      <section className="wb-panel p-4 sm:p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Document tools:
            </span>
            {loadingCaps ? (
              <StatusTag tone="neutral" label="CHECKING..." />
            ) : (
              <>
                <StatusTag
                  tone={caps?.soffice_available ? "ok" : "err"}
                  label={caps?.soffice_available ? "SOFFICE AVAILABLE" : "SOFFICE MISSING"}
                />
                <StatusTag
                  tone={caps?.pandoc_available ? "ok" : "err"}
                  label={caps?.pandoc_available ? "PANDOC AVAILABLE" : "PANDOC MISSING"}
                />
                <StatusTag
                  tone={caps?.typst_available ? "ok" : "err"}
                  label={caps?.typst_available ? "TYPST AVAILABLE" : "TYPST MISSING"}
                />
                <StatusTag
                  tone={caps?.ai_backend === "none" ? "neutral" : "ok"}
                  label={`AI: ${(caps?.ai_backend ?? "none").toUpperCase()}`}
                />
              </>
            )}
          </div>

          <button
            type="button"
            onClick={() => void loadCapabilities()}
            disabled={loadingCaps}
            className="wb-btn-secondary text-xs"
          >
            {loadingCaps ? "Checking..." : "Re-check Tools"}
          </button>
        </div>

        {missingCli && caps && (
          <div
            className="rounded-[4px] border p-3.5 flex flex-wrap items-center justify-between gap-3"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-default)",
            }}
          >
            <div className="space-y-1 min-w-0">
              <p className="text-xs font-medium" style={{ color: "var(--text-primary)" }}>
                Install optional document CLIs via Windows winget for Layout DOCX/PDF conversion:
              </p>
              <code className="block font-mono text-xs break-all" style={{ color: "var(--text-secondary)" }}>
                {caps.install_hint}
              </code>
            </div>
            <button
              type="button"
              onClick={() => void handleCopyInstallCmd()}
              className="wb-btn-secondary text-xs"
            >
              {copiedCmd ? "Copied" : "Copy Command"}
            </button>
          </div>
        )}
      </section>

      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div className="space-y-2">
          <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            Conversion workflow
          </span>
          <div className="grid grid-cols-1 gap-2 md:grid-cols-3" role="group" aria-label="Document conversion mode">
            {DIRECTIONS.map((item) => {
              const active = direction === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => handleSelectDirection(item.id)}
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

        {direction === "pdf-ai" && (
          <div
            className="rounded-[4px] border p-3.5 space-y-3"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-default)",
            }}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <StatusTag tone="neutral" label="OPT-IN AI" />
                <span className="text-xs" style={{ color: "var(--text-secondary)" }}>
                  Extracted PDF text is sent page-by-page to your configured backend ({caps?.ai_backend ?? "none"}). Configure in #ai.
                </span>
              </div>
            </div>

            <div className="space-y-1.5 max-w-xs">
              <label
                htmlFor="docs-ai-output-format"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                AI Structure output target
              </label>
              <select
                id="docs-ai-output-format"
                value={aiOutputFormat}
                onChange={(e) => setAiOutputFormat(e.target.value as AiStructureOutput)}
                className="wb-input w-full text-sm"
              >
                <option value="docx">DOCX via Pandoc (recommended)</option>
                <option value="markdown">Validated Markdown (.md only)</option>
              </select>
            </div>
          </div>
        )}

        <div
          className="rounded-[4px] border p-3.5 space-y-2"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-default)",
          }}
        >
          <label
            htmlFor="docs-file-input"
            className="block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            {direction === "docx-pdf"
              ? "DOCX document (.docx, max 50 MiB; ZIP + word/document.xml verified)"
              : "PDF document (.pdf, max 50 MiB; magic bytes verified)"}
          </label>
          <input
            ref={fileInputRef}
            id="docs-file-input"
            type="file"
            accept={direction === "docx-pdf" ? ".docx,application/vnd.openxmlformats-officedocument.wordprocessingml.document" : ".pdf,application/pdf"}
            onChange={(e) => {
              setSelectedFile(e.target.files?.[0] ?? null);
              if (error) setError(null);
            }}
            className="block w-full text-sm file:mr-3 file:min-h-[44px] file:rounded-[4px] file:border file:px-3 file:py-2 file:font-medium file:cursor-pointer"
          />
          {selectedFile && (
            <p className="font-mono text-xs" style={{ color: "var(--text-secondary)" }}>
              Selected: {selectedFile.name} ({selectedFile.size} bytes)
            </p>
          )}
        </div>

        <div className="flex justify-end">
          <button
            type="submit"
            disabled={submitting}
            className="wb-btn-primary"
          >
            {submitting ? "Enqueuing..." : "Enqueue Conversion Job"}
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

      {!activeJob ? (
        <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          No document conversion job queued yet. Choose a workflow and file above to convert via LibreOffice or AI Structure validation.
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

            <div className="flex items-center gap-2">
              {(activeJob.status === "queued" || activeJob.status === "running") && (
                <button
                  type="button"
                  disabled={cancelling}
                  onClick={() => void handleCancel()}
                  className="wb-btn-secondary text-xs"
                >
                  {cancelling ? "Cancelling..." : "Cancel Job"}
                </button>
              )}
              {activeJob.status === "completed" && activeJob.has_output && (
                <a
                  href={`/api/jobs/${activeJob.id}/download`}
                  download={activeJob.output_filename ?? "converted-doc"}
                  className="wb-btn-primary inline-flex items-center text-xs no-underline"
                >
                  Download {activeJob.output_filename ?? "Document"}
                </a>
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

          {report && (
            <div className="space-y-2 border-t pt-4" style={{ borderColor: "var(--border-subtle)" }}>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="text-sm font-semibold">AI Token Fidelity Report</h3>
                <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                  {report.total_pages} pages | Avg recall {report.avg_recall_pct}% | Flagged: {report.flagged_pages}
                </span>
              </div>
              <div className="overflow-x-auto">
                <table className="w-full border-collapse text-left text-xs font-mono">
                  <thead>
                    <tr className="border-b" style={{ borderColor: "var(--border-default)", color: "var(--text-secondary)" }}>
                      <th className="py-1.5 pr-3">Page</th>
                      <th className="py-1.5 pr-3">Source Tokens</th>
                      <th className="py-1.5 pr-3">Output Tokens</th>
                      <th className="py-1.5 pr-3">Recall</th>
                      <th className="py-1.5">Status</th>
                    </tr>
                  </thead>
                  <tbody>
                    {report.pages.map((p) => (
                      <tr key={p.page} className="border-b" style={{ borderColor: "var(--border-subtle)" }}>
                        <td className="py-1.5 pr-3 tabular-nums">{p.page}</td>
                        <td className="py-1.5 pr-3 tabular-nums">{p.source_tokens}</td>
                        <td className="py-1.5 pr-3 tabular-nums">{p.output_tokens}</td>
                        <td className="py-1.5 pr-3 tabular-nums">{p.recall_pct}%</td>
                        <td className="py-1.5">
                          <StatusTag
                            tone={p.high_deviation ? "err" : "ok"}
                            label={p.high_deviation ? "HIGH DEVIATION" : "VERIFIED"}
                          />
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )}
        </section>
      )}
    </div>
  );
}
