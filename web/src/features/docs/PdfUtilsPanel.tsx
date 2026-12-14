import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  compressPdfFile,
  fetchAppPreferences,
  inspectPdfFile,
  mergePdfFiles,
  rotatePdfFile,
  splitPdfFile,
  watermarkPdfFile,
} from "../../lib/api";
import type {
  AppPreferences,
  PdfInspectResponse,
  PdfToolResponse,
  WatermarkPosition,
} from "../../lib/types";
import { PdfPageOrganizer } from "./PdfPageOrganizer";

type PdfOperation =
  | "organize"
  | "inspect"
  | "merge"
  | "split"
  | "rotate"
  | "watermark"
  | "compress";

const OPERATIONS: Array<{ id: PdfOperation; label: string; detail: string }> = [
  {
    id: "organize",
    label: "Organize Pages",
    detail: "Visual thumbnails: drag-and-drop reorder, rotate, duplicate & delete",
  },
  { id: "inspect", label: "Inspect", detail: "Read page count, sizes, rotations & metadata" },
  { id: "merge", label: "Merge", detail: "Combine multiple PDFs via drag-and-drop order" },
  { id: "split", label: "Split", detail: "Extract specific page ranges like 1-3, 5" },
  { id: "rotate", label: "Rotate", detail: "Rotate all or selected pages by 90 / 180 / 270 deg" },
  { id: "watermark", label: "Watermark", detail: "Stamp clean ASCII text across pages" },
  { id: "compress", label: "Compress", detail: "Prune unused objects & deflate streams" },
];

function createMinimalDemoPdf(filename: string, pages: string[]): File {
  const encoder = new TextEncoder();
  const chunks: string[] = [];
  const offsets: number[] = [0];
  let byteOffset = 0;

  const pushStr = (s: string) => {
    chunks.push(s);
    byteOffset += encoder.encode(s).length;
  };

  const escapePdfText = (t: string) =>
    t.replace(/\\/g, "\\\\").replace(/\(/g, "\\(").replace(/\)/g, "\\)");

  pushStr("%PDF-1.4\n");

  // 1: Catalog, 2: Pages, 3: Helvetica Font, then pairs of (Page, Content)
  const pageIds: number[] = [];
  for (let i = 0; i < pages.length; i++) {
    pageIds.push(4 + i * 2);
  }

  offsets.push(byteOffset);
  pushStr("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

  offsets.push(byteOffset);
  pushStr(
    `2 0 obj\n<< /Type /Pages /Kids [${pageIds.map((id) => `${id} 0 R`).join(" ")}] /Count ${pages.length} >>\nendobj\n`
  );

  offsets.push(byteOffset);
  pushStr("3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n");

  for (let i = 0; i < pages.length; i++) {
    const pageObjId = 4 + i * 2;
    const contentObjId = pageObjId + 1;
    const stream = `BT /F1 18 Tf 72 720 Td (${escapePdfText(pages[i])}) Tj ET\n`;

    offsets.push(byteOffset);
    pushStr(
      `${pageObjId} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents ${contentObjId} 0 R >>\nendobj\n`
    );

    offsets.push(byteOffset);
    pushStr(
      `${contentObjId} 0 obj\n<< /Length ${stream.length} >>\nstream\n${stream}endstream\nendobj\n`
    );
  }

  const xrefPos = byteOffset;
  pushStr(`xref\n0 ${offsets.length}\n`);
  pushStr("0000000000 65535 f \n");
  for (let i = 1; i < offsets.length; i++) {
    pushStr(`${String(offsets[i]).padStart(10, "0")} 00000 n \n`);
  }
  pushStr(
    `trailer\n<< /Size ${offsets.length} /Root 1 0 R >>\nstartxref\n${xrefPos}\n%%EOF\n`
  );

  return new File(chunks, filename, { type: "application/pdf" });
}

export function PdfUtilsPanel() {
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const [operation, setOperation] = useState<PdfOperation>("organize");
  const [prefs, setPrefs] = useState<AppPreferences | null>(null);
  const [selectedFiles, setSelectedFiles] = useState<File[]>([]);
  const [dropActive, setDropActive] = useState<boolean>(false);
  const [dragMergeIdx, setDragMergeIdx] = useState<number | null>(null);
  const [dragMergeOverIdx, setDragMergeOverIdx] = useState<number | null>(null);
  const [splitRanges, setSplitRanges] = useState<string>("1");
  const [rotateAngle, setRotateAngle] = useState<90 | 180 | 270>(90);
  const [targetPages, setTargetPages] = useState<string>("");
  const [watermarkText, setWatermarkText] = useState<string>("CONFIDENTIAL");
  const [watermarkSize, setWatermarkSize] = useState<number>(42);
  const [watermarkPos, setWatermarkPos] = useState<WatermarkPosition>("center");

  const [busy, setBusy] = useState<boolean>(false);
  const [inspectResult, setInspectResult] = useState<PdfInspectResponse | null>(null);
  const [toolResult, setToolResult] = useState<PdfToolResponse | null>(null);
  const [showInlinePreview, setShowInlinePreview] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    fetchAppPreferences()
      .then((res) => {
        if (active) setPrefs(res);
      })
      .catch(() => {
        // Non-fatal; fallback to defaults
      });
    return () => {
      active = false;
    };
  }, []);

  const maxPdfMb = prefs?.max_pdf_upload_mb ?? 250;
  const maxMergeFiles = prefs?.max_pdf_merge_files ?? 20;

  const handleOrganizerError = useCallback((msg: string | null) => {
    setError(msg);
  }, []);

  const handleOrganizerSuccess = useCallback((res: PdfToolResponse) => {
    setToolResult(res);
    setInspectResult(null);
    setShowInlinePreview(false);
  }, []);

  function handleReorderMergeFile(fromIdx: number, toIdx: number) {
    if (fromIdx === toIdx) return;
    setSelectedFiles((prev) => {
      if (
        fromIdx < 0 ||
        toIdx < 0 ||
        fromIdx >= prev.length ||
        toIdx >= prev.length
      ) {
        return prev;
      }
      const next = [...prev];
      const [moved] = next.splice(fromIdx, 1);
      next.splice(toIdx, 0, moved);
      return next;
    });
  }

  function handleRemoveFile(idx: number) {
    setSelectedFiles((prev) => prev.filter((_, i) => i !== idx));
  }

  function handleSelectOperation(next: PdfOperation) {
    setOperation(next);
    setError(null);
    setShowInlinePreview(false);
    if (next !== "merge" && selectedFiles.length > 1) {
      setSelectedFiles([selectedFiles[0]]);
    }
  }

  function handleLoadDemo() {
    setError(null);
    if (operation === "merge") {
      setSelectedFiles([
        createMinimalDemoPdf("demo-part-a.pdf", [
          "DevBox Demo PDF Part A - Page 1",
          "DevBox Demo PDF Part A - Page 2",
        ]),
        createMinimalDemoPdf("demo-part-b.pdf", ["DevBox Demo PDF Part B - Page 1"]),
      ]);
    } else {
      setSelectedFiles([
        createMinimalDemoPdf("demo-document.pdf", [
          "DevBox Demo PDF - Page 1",
          "DevBox Demo PDF - Page 2",
          "DevBox Demo PDF - Page 3",
        ]),
      ]);
      setSplitRanges("1, 3");
    }
  }

  function handleMoveFile(idx: number, delta: -1 | 1) {
    const target = idx + delta;
    if (target < 0 || target >= selectedFiles.length) return;
    const copy = [...selectedFiles];
    const tmp = copy[idx];
    copy[idx] = copy[target];
    copy[target] = tmp;
    setSelectedFiles(copy);
  }

  function handleClear() {
    setSelectedFiles([]);
    setInspectResult(null);
    setToolResult(null);
    setShowInlinePreview(false);
    setError(null);
    if (fileInputRef.current) {
      fileInputRef.current.value = "";
    }
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setShowInlinePreview(false);

    if (selectedFiles.length === 0) {
      setError("Select or load at least one PDF file first.");
      return;
    }
    if (operation === "merge" && selectedFiles.length < 2) {
      setError("Select at least 2 PDF files to merge.");
      return;
    }
    if (operation === "split" && !splitRanges.trim()) {
      setError("Enter a page range such as 1-2, 3.");
      return;
    }
    if (operation === "watermark" && !watermarkText.trim()) {
      setError("Enter watermark text before applying.");
      return;
    }

    setBusy(true);
    try {
      if (operation === "inspect") {
        const res = await inspectPdfFile(selectedFiles[0]);
        setInspectResult(res);
        setToolResult(null);
      } else if (operation === "merge") {
        const res = await mergePdfFiles(selectedFiles);
        setToolResult(res);
        setInspectResult(null);
      } else if (operation === "split") {
        const res = await splitPdfFile(selectedFiles[0], splitRanges);
        setToolResult(res);
        setInspectResult(null);
      } else if (operation === "rotate") {
        const res = await rotatePdfFile(selectedFiles[0], rotateAngle, targetPages);
        setToolResult(res);
        setInspectResult(null);
      } else if (operation === "watermark") {
        const res = await watermarkPdfFile(selectedFiles[0], {
          text: watermarkText,
          fontSize: watermarkSize,
          position: watermarkPos,
          pages: targetPages,
        });
        setToolResult(res);
        setInspectResult(null);
      } else {
        const res = await compressPdfFile(selectedFiles[0]);
        setToolResult(res);
        setInspectResult(null);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "PDF operation failed.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-5">
      <section className="wb-panel p-4 sm:p-5 space-y-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <StatusTag tone="ok" label="PURE RUST LOPDF" />
          <StatusTag tone="neutral" label="LOCAL ONLY" />
          <StatusTag tone="neutral" label={`MAX ${maxPdfMb} MIB`} />
        </div>
        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
          Visually organize pages with thumbnails (drag-and-drop reorder, rotate, duplicate, delete), merge, split, rotate, watermark, and compress PDFs locally. Limit adjustable in System &amp; Tools -&gt; Configure.
        </p>
      </section>

      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div className="space-y-2">
          <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            PDF operation
          </span>
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3" role="group" aria-label="PDF operation">
            {OPERATIONS.map((op) => {
              const active = operation === op.id;
              return (
                <button
                  key={op.id}
                  type="button"
                  onClick={() => handleSelectOperation(op.id)}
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
                  <div className="text-sm font-semibold">{op.label}</div>
                  <div className="text-xs opacity-85">{op.detail}</div>
                </button>
              );
            })}
          </div>
        </div>

        <div
          onDragOver={(e) => {
            if (dragMergeIdx !== null) return;
            e.preventDefault();
            if (!dropActive) setDropActive(true);
          }}
          onDragLeave={() => setDropActive(false)}
          onDrop={(e) => {
            if (dragMergeIdx !== null) return;
            e.preventDefault();
            setDropActive(false);
            const dropped = Array.from(e.dataTransfer.files).filter(
              (f) => f.type === "application/pdf" || /\.pdf$/i.test(f.name)
            );
            if (dropped.length === 0) return;
            if (operation === "merge") {
              setSelectedFiles((prev) => [...prev, ...dropped]);
            } else {
              setSelectedFiles([dropped[0]]);
            }
            setError(null);
          }}
          className="space-y-2 rounded-[4px] border p-3 transition-[border-color]"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: dropActive
              ? "var(--accent-primary)"
              : "var(--border-default)",
            outline: dropActive
              ? "2px dashed var(--accent-primary)"
              : undefined,
          }}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <label
              htmlFor="pdf-utils-file"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              {operation === "merge"
                ? `Drop or select PDF files to merge (2 to ${maxMergeFiles} files, max ${maxPdfMb} MiB)`
                : `Drop or select a PDF file (max ${maxPdfMb} MiB)`}
            </label>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={handleLoadDemo}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                {operation === "merge" ? "Load 2 Demo PDFs" : "Load Demo PDF"}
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
            id="pdf-utils-file"
            type="file"
            multiple={operation === "merge"}
            accept=".pdf,application/pdf"
            onChange={(e) => {
              const list = e.target.files ? Array.from(e.target.files) : [];
              if (operation === "merge" && selectedFiles.length > 0 && list.length > 0) {
                setSelectedFiles((prev) => [...prev, ...list]);
              } else {
                setSelectedFiles(list);
              }
              setError(null);
            }}
            className="block w-full text-sm file:mr-3 file:min-h-[44px] file:rounded-[4px] file:border file:px-3 file:py-2 file:font-medium file:cursor-pointer"
          />

          {selectedFiles.length > 0 && (
            <div
              className="rounded-[4px] border p-2.5 space-y-2"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              {operation === "merge" && selectedFiles.length > 1 && (
                <p
                  className="text-[11px] font-mono"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Drag rows to reorder merge sequence, or use Up / Down buttons.
                </p>
              )}
              {selectedFiles.map((file, idx) => {
                const isMerge = operation === "merge";
                const isDropTarget =
                  isMerge && dragMergeOverIdx === idx && dragMergeIdx !== idx;
                return (
                  <div
                    key={`${file.name}-${idx}`}
                    draggable={isMerge && selectedFiles.length > 1}
                    onDragStart={(e) => {
                      if (!isMerge) return;
                      e.stopPropagation();
                      setDragMergeIdx(idx);
                      e.dataTransfer.effectAllowed = "move";
                      e.dataTransfer.setData("text/plain", String(idx));
                    }}
                    onDragOver={(e) => {
                      if (!isMerge || dragMergeIdx === null) return;
                      e.preventDefault();
                      e.stopPropagation();
                      if (dragMergeOverIdx !== idx) setDragMergeOverIdx(idx);
                    }}
                    onDrop={(e) => {
                      if (!isMerge || dragMergeIdx === null) return;
                      e.preventDefault();
                      e.stopPropagation();
                      handleReorderMergeFile(dragMergeIdx, idx);
                      setDragMergeIdx(null);
                      setDragMergeOverIdx(null);
                    }}
                    onDragEnd={() => {
                      setDragMergeIdx(null);
                      setDragMergeOverIdx(null);
                    }}
                    className={`flex flex-wrap items-center justify-between gap-2 rounded-[4px] border px-2.5 py-1.5 text-xs font-mono ${
                      isMerge && selectedFiles.length > 1
                        ? "cursor-grab active:cursor-grabbing"
                        : ""
                    }`}
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: isDropTarget
                        ? "var(--accent-primary)"
                        : "var(--border-subtle)",
                      outline: isDropTarget
                        ? "2px dashed var(--accent-primary)"
                        : undefined,
                    }}
                  >
                    <span className="truncate">
                      {idx + 1}. {file.name} ({(file.size / 1024).toFixed(1)} KB)
                    </span>
                    {isMerge && (
                      <div className="flex items-center gap-1.5">
                        {selectedFiles.length > 1 && (
                          <>
                            <button
                              type="button"
                              disabled={idx === 0}
                              onClick={() => handleMoveFile(idx, -1)}
                              className="wb-btn-secondary text-xs min-h-[44px]"
                            >
                              Up
                            </button>
                            <button
                              type="button"
                              disabled={idx === selectedFiles.length - 1}
                              onClick={() => handleMoveFile(idx, 1)}
                              className="wb-btn-secondary text-xs min-h-[44px]"
                            >
                              Down
                            </button>
                          </>
                        )}
                        <button
                          type="button"
                          onClick={() => handleRemoveFile(idx)}
                          className="wb-btn-secondary text-xs min-h-[44px]"
                          style={{ color: "var(--status-err)" }}
                        >
                          Remove
                        </button>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {operation === "organize" && (
          <PdfPageOrganizer
            file={selectedFiles[0] ?? null}
            onExportSuccess={handleOrganizerSuccess}
            onError={handleOrganizerError}
          />
        )}

        {operation === "split" && (
          <div className="space-y-1.5">
            <label
              htmlFor="pdf-split-ranges"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Pages to keep (example: 1-3, 5)
            </label>
            <input
              id="pdf-split-ranges"
              type="text"
              value={splitRanges}
              onChange={(e) => setSplitRanges(e.target.value)}
              placeholder="1-3, 5"
              className="wb-input w-full font-mono text-sm min-h-[44px]"
            />
          </div>
        )}

        {operation === "rotate" && (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Clockwise rotation angle
              </span>
              <div className="grid grid-cols-3 gap-2">
                {([90, 180, 270] as const).map((deg) => {
                  const active = rotateAngle === deg;
                  return (
                    <button
                      key={deg}
                      type="button"
                      onClick={() => setRotateAngle(deg)}
                      aria-pressed={active}
                      className="min-h-[44px] rounded-[4px] border font-mono text-sm font-medium cursor-pointer"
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
                      {deg} deg
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="space-y-1.5">
              <label
                htmlFor="pdf-rotate-pages"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Target pages (leave blank for all)
              </label>
              <input
                id="pdf-rotate-pages"
                type="text"
                value={targetPages}
                onChange={(e) => setTargetPages(e.target.value)}
                placeholder="All pages (or e.g. 1, 3)"
                className="wb-input w-full font-mono text-sm min-h-[44px]"
              />
            </div>
          </div>
        )}

        {operation === "watermark" && (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="space-y-1.5 sm:col-span-2">
              <label
                htmlFor="pdf-wm-text"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Watermark text (ASCII, max 80 chars)
              </label>
              <input
                id="pdf-wm-text"
                type="text"
                maxLength={80}
                value={watermarkText}
                onChange={(e) => setWatermarkText(e.target.value)}
                placeholder="CONFIDENTIAL"
                className="wb-input w-full text-sm min-h-[44px]"
              />
            </div>

            <div className="space-y-1.5">
              <label
                htmlFor="pdf-wm-size"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Font size (14-96 pt)
              </label>
              <input
                id="pdf-wm-size"
                type="number"
                min={14}
                max={96}
                value={watermarkSize}
                onChange={(e) => setWatermarkSize(Number(e.target.value) || 42)}
                className="wb-input w-full font-mono text-sm min-h-[44px]"
              />
            </div>

            <div className="space-y-1.5">
              <label
                htmlFor="pdf-wm-pos"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Position
              </label>
              <select
                id="pdf-wm-pos"
                value={watermarkPos}
                onChange={(e) => setWatermarkPos(e.target.value as WatermarkPosition)}
                className="wb-input w-full min-h-[44px]"
              >
                <option value="center">Center (Diagonal)</option>
                <option value="top">Top Header</option>
                <option value="bottom">Bottom Footer</option>
              </select>
            </div>
          </div>
        )}

        {operation !== "organize" && (
          <div className="flex justify-end">
            <button
              type="submit"
              disabled={busy}
              className="wb-btn-primary min-h-[44px]"
            >
              {busy ? "Processing..." : `Run ${OPERATIONS.find((o) => o.id === operation)?.label ?? "PDF Tool"}`}
            </button>
          </div>
        )}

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

      {!inspectResult && !toolResult && (
        <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          No PDF output yet. Select a file or load a demo PDF above to inspect, merge, split, rotate, watermark, or compress locally.
        </section>
      )}

      {inspectResult && (
        <section className="wb-panel p-4 sm:p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-base font-semibold">{inspectResult.filename}</h2>
            <div className="flex flex-wrap items-center gap-2">
              <StatusTag tone="ok" label={`${inspectResult.page_count} PAGES`} />
              <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                PDF {inspectResult.version} | {(inspectResult.file_bytes / 1024).toFixed(1)} KB
              </span>
            </div>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs font-mono tabular-nums">
              <thead>
                <tr className="border-b" style={{ borderColor: "var(--border-subtle)" }}>
                  <th className="py-2 pr-4">Page</th>
                  <th className="py-2 pr-4">Width (pt)</th>
                  <th className="py-2 pr-4">Height (pt)</th>
                  <th className="py-2">Rotation</th>
                </tr>
              </thead>
              <tbody>
                {inspectResult.pages.map((p) => (
                  <tr key={p.page} className="border-b" style={{ borderColor: "var(--border-subtle)" }}>
                    <td className="py-2 pr-4">{p.page}</td>
                    <td className="py-2 pr-4">{p.width_pt}</td>
                    <td className="py-2 pr-4">{p.height_pt}</td>
                    <td className="py-2">{p.rotation} deg</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}

      {toolResult && (
        <section className="wb-panel p-4 sm:p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-1 min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-semibold">{toolResult.download_filename}</h2>
                <StatusTag tone="ok" label={toolResult.operation.toUpperCase()} />
                <StatusTag tone="neutral" label={`${toolResult.page_count} PAGES`} />
              </div>
              <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                Input: {(toolResult.input_bytes / 1024).toFixed(1)} KB | Output: {(toolResult.output_bytes / 1024).toFixed(1)} KB
                {toolResult.saved_pct !== null ? ` | Delta: ${toolResult.saved_pct}%` : ""}
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => setShowInlinePreview((prev) => !prev)}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                {showInlinePreview ? "Hide PDF Preview" : "Preview PDF"}
              </button>
              <a
                href={toolResult.download_url}
                download={toolResult.download_filename}
                className="wb-btn-primary inline-flex items-center text-xs min-h-[44px] no-underline"
              >
                Download PDF
              </a>
            </div>
          </div>

          {showInlinePreview && (
            <div
              className="rounded-[4px] border overflow-hidden"
              style={{ borderColor: "var(--border-default)" }}
            >
              <iframe
                title={toolResult.download_filename}
                src={toolResult.inline_preview_url}
                className="w-full h-[500px]"
              />
            </div>
          )}
        </section>
      )}
    </div>
  );
}
