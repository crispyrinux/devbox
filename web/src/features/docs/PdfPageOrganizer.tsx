import { useEffect, useRef, useState } from "react";
import * as pdfjsLib from "pdfjs-dist";
import { organizePdfFile } from "../../lib/api";
import type { PdfToolResponse } from "../../lib/types";

pdfjsLib.GlobalWorkerOptions.workerSrc = new URL(
  "pdfjs-dist/build/pdf.worker.min.mjs",
  import.meta.url
).toString();

interface PageCardItem {
  uid: string;
  page: number;
  rotate: number;
}

interface PdfPageOrganizerProps {
  file: File | null;
  onExportSuccess: (res: PdfToolResponse) => void;
  onError: (msg: string | null) => void;
}

interface ThumbnailCanvasProps {
  pdfDoc: pdfjsLib.PDFDocumentProxy;
  pageNumber: number;
  rotate: number;
}

function PdfThumbnailCanvas({
  pdfDoc,
  pageNumber,
  rotate,
}: ThumbnailCanvasProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [visible, setVisible] = useState(false);
  const [rendered, setRendered] = useState(false);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          setVisible(true);
          observer.disconnect();
        }
      },
      { rootMargin: "200px" }
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    let renderTask: pdfjsLib.RenderTask | null = null;

    async function draw() {
      const canvas = canvasRef.current;
      if (!canvas) return;
      try {
        const page = await pdfDoc.getPage(pageNumber);
        if (cancelled) return;
        const baseViewport = page.getViewport({ scale: 1 });
        const targetCssWidth = 176;
        const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
        const scale = (targetCssWidth / Math.max(baseViewport.width, 1)) * dpr;
        const viewport = page.getViewport({ scale });

        canvas.width = Math.max(1, Math.floor(viewport.width));
        canvas.height = Math.max(1, Math.floor(viewport.height));

        const ctx = canvas.getContext("2d");
        if (!ctx || cancelled) return;

        renderTask = page.render({
          canvas,
          canvasContext: ctx,
          viewport,
        });
        await renderTask.promise;
        if (!cancelled) setRendered(true);
      } catch {
        // Cancelled or non-renderable page
      }
    }

    void draw();
    return () => {
      cancelled = true;
      if (renderTask) {
        renderTask.cancel();
      }
    };
  }, [pdfDoc, pageNumber, visible]);

  return (
    <div
      ref={containerRef}
      className="flex h-44 w-full items-center justify-center overflow-hidden rounded-[4px] border p-2"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <canvas
        ref={canvasRef}
        className="max-h-full max-w-full transition-transform duration-150"
        style={{
          transform: `rotate(${rotate}deg)`,
          opacity: rendered ? 1 : 0.2,
        }}
      />
    </div>
  );
}

export function PdfPageOrganizer({
  file,
  onExportSuccess,
  onError,
}: PdfPageOrganizerProps) {
  const [pdfDoc, setPdfDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const [totalSourcePages, setTotalSourcePages] = useState<number>(0);
  const [cards, setCards] = useState<PageCardItem[]>([]);
  const [loadingPdf, setLoadingPdf] = useState<boolean>(false);
  const [exporting, setExporting] = useState<boolean>(false);
  const [draggingUid, setDraggingUid] = useState<string | null>(null);
  const [dragOverUid, setDragOverUid] = useState<string | null>(null);
  const seqRef = useRef<number>(1);

  useEffect(() => {
    let active = true;
    let loadingTask: pdfjsLib.PDFDocumentLoadingTask | null = null;

    if (!file) {
      setPdfDoc(null);
      setCards([]);
      setTotalSourcePages(0);
      return;
    }

    async function load() {
      setLoadingPdf(true);
      onError(null);
      try {
        const buffer = await file!.arrayBuffer();
        loadingTask = pdfjsLib.getDocument({ data: new Uint8Array(buffer) });
        const doc = await loadingTask.promise;
        if (!active) {
          await loadingTask.destroy();
          return;
        }
        setPdfDoc(doc);
        setTotalSourcePages(doc.numPages);
        const initial: PageCardItem[] = Array.from(
          { length: doc.numPages },
          (_, idx) => ({
            uid: `p-${idx + 1}-${seqRef.current++}`,
            page: idx + 1,
            rotate: 0,
          })
        );
        setCards(initial);
      } catch (err) {
        if (active) {
          setPdfDoc(null);
          setCards([]);
          onError(
            err instanceof Error
              ? `Failed rendering PDF pages: ${err.message}`
              : "Failed rendering PDF pages."
          );
        }
      } finally {
        if (active) setLoadingPdf(false);
      }
    }

    void load();
    return () => {
      active = false;
      if (loadingTask) {
        void loadingTask.destroy();
      }
    };
  }, [file, onError]);

  function handleReorder(fromUid: string, toUid: string) {
    if (fromUid === toUid) return;
    setCards((prev) => {
      const next = [...prev];
      const fromIdx = next.findIndex((c) => c.uid === fromUid);
      const toIdx = next.findIndex((c) => c.uid === toUid);
      if (fromIdx === -1 || toIdx === -1) return prev;
      const [moved] = next.splice(fromIdx, 1);
      next.splice(toIdx, 0, moved);
      return next;
    });
  }

  function handleMoveStep(idx: number, delta: -1 | 1) {
    const target = idx + delta;
    setCards((prev) => {
      if (target < 0 || target >= prev.length) return prev;
      const next = [...prev];
      const tmp = next[idx];
      next[idx] = next[target];
      next[target] = tmp;
      return next;
    });
  }

  function handleRotate(uid: string) {
    setCards((prev) =>
      prev.map((c) =>
        c.uid === uid ? { ...c, rotate: (c.rotate + 90) % 360 } : c
      )
    );
  }

  function handleDuplicate(idx: number) {
    setCards((prev) => {
      const src = prev[idx];
      if (!src) return prev;
      const copy: PageCardItem = {
        uid: `p-${src.page}-${seqRef.current++}`,
        page: src.page,
        rotate: src.rotate,
      };
      const next = [...prev];
      next.splice(idx + 1, 0, copy);
      return next;
    });
  }

  function handleRemove(uid: string) {
    setCards((prev) => {
      if (prev.length <= 1) return prev;
      return prev.filter((c) => c.uid !== uid);
    });
  }

  function handleResetPages() {
    if (totalSourcePages <= 0) return;
    setCards(
      Array.from({ length: totalSourcePages }, (_, idx) => ({
        uid: `p-${idx + 1}-${seqRef.current++}`,
        page: idx + 1,
        rotate: 0,
      }))
    );
  }

  async function handleExport() {
    if (!file || cards.length === 0) {
      onError("Select a PDF file and keep at least one page.");
      return;
    }
    setExporting(true);
    onError(null);
    try {
      const plan = cards.map((c) => ({ page: c.page, rotate: c.rotate }));
      const res = await organizePdfFile(file, plan);
      onExportSuccess(res);
    } catch (err) {
      onError(
        err instanceof Error ? err.message : "Failed exporting organized PDF."
      );
    } finally {
      setExporting(false);
    }
  }

  if (!file) {
    return (
      <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
        Upload or drop a PDF (or click Load Demo PDF) to preview page
        thumbnails, drag-and-drop their order, rotate individual pages,
        duplicate, or remove pages.
      </p>
    );
  }

  if (loadingPdf) {
    return (
      <p
        role="status"
        className="font-mono text-xs"
        style={{ color: "var(--text-secondary)" }}
      >
        Rendering PDF page thumbnails locally in browser...
      </p>
    );
  }

  if (!pdfDoc || cards.length === 0) {
    return null;
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
          Showing {cards.length} output page(s) from {totalSourcePages} source
          page(s). Drag any page card to reorder.
        </p>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={handleResetPages}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            Reset Pages
          </button>
          <button
            type="button"
            disabled={exporting}
            onClick={() => void handleExport()}
            className="wb-btn-primary text-xs min-h-[44px]"
          >
            {exporting ? "Exporting PDF..." : "Export Organized PDF"}
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4">
        {cards.map((card, idx) => {
          const isDropTarget =
            dragOverUid === card.uid && draggingUid !== card.uid;
          const isDragging = draggingUid === card.uid;
          return (
            <div
              key={card.uid}
              draggable
              onDragStart={(e) => {
                setDraggingUid(card.uid);
                e.dataTransfer.effectAllowed = "move";
                e.dataTransfer.setData("text/plain", card.uid);
              }}
              onDragOver={(e) => {
                e.preventDefault();
                e.dataTransfer.dropEffect = "move";
                if (dragOverUid !== card.uid) setDragOverUid(card.uid);
              }}
              onDragLeave={() => {
                if (dragOverUid === card.uid) setDragOverUid(null);
              }}
              onDrop={(e) => {
                e.preventDefault();
                if (draggingUid) {
                  handleReorder(draggingUid, card.uid);
                }
                setDraggingUid(null);
                setDragOverUid(null);
              }}
              onDragEnd={() => {
                setDraggingUid(null);
                setDragOverUid(null);
              }}
              className="rounded-[4px] border p-2.5 space-y-2 cursor-grab active:cursor-grabbing transition-[border-color,opacity]"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: isDropTarget
                  ? "var(--accent-primary)"
                  : "var(--border-default)",
                outline: isDropTarget
                  ? "2px dashed var(--accent-primary)"
                  : undefined,
                opacity: isDragging ? 0.5 : 1,
              }}
            >
              <div className="flex items-center justify-between gap-1 font-mono text-xs tabular-nums">
                <span className="font-semibold">
                  #{idx + 1}{" "}
                  <span style={{ color: "var(--text-secondary)" }}>
                    (src p.{card.page})
                  </span>
                </span>
                {card.rotate > 0 && (
                  <span
                    className="rounded-[4px] border px-1.5 py-0.5 text-[11px]"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    {card.rotate} deg
                  </span>
                )}
              </div>

              <PdfThumbnailCanvas
                pdfDoc={pdfDoc}
                pageNumber={card.page}
                rotate={card.rotate}
              />

              <div className="grid grid-cols-5 gap-1">
                <button
                  type="button"
                  disabled={idx === 0}
                  onClick={() => handleMoveStep(idx, -1)}
                  title="Move page earlier"
                  aria-label={`Move page ${idx + 1} earlier`}
                  className="wb-btn-secondary px-1 text-xs min-h-[44px]"
                >
                  &lt;
                </button>
                <button
                  type="button"
                  disabled={idx === cards.length - 1}
                  onClick={() => handleMoveStep(idx, 1)}
                  title="Move page later"
                  aria-label={`Move page ${idx + 1} later`}
                  className="wb-btn-secondary px-1 text-xs min-h-[44px]"
                >
                  &gt;
                </button>
                <button
                  type="button"
                  onClick={() => handleRotate(card.uid)}
                  title="Rotate clockwise 90 deg"
                  aria-label={`Rotate page ${idx + 1}`}
                  className="wb-btn-secondary px-1 text-xs font-mono min-h-[44px]"
                >
                  90
                </button>
                <button
                  type="button"
                  onClick={() => handleDuplicate(idx)}
                  title="Duplicate page"
                  aria-label={`Duplicate page ${idx + 1}`}
                  className="wb-btn-secondary px-1 text-xs font-mono min-h-[44px]"
                >
                  +1
                </button>
                <button
                  type="button"
                  disabled={cards.length <= 1}
                  onClick={() => handleRemove(card.uid)}
                  title="Remove page"
                  aria-label={`Remove page ${idx + 1}`}
                  className="wb-btn-secondary px-1 text-xs font-mono min-h-[44px]"
                  style={{ color: "var(--status-err)" }}
                >
                  X
                </button>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
