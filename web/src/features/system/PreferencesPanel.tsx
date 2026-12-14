import { useState, type FormEvent } from "react";
import type { AppPreferences } from "../../lib/types";

interface PreferencesPanelProps {
  preferences: AppPreferences;
  onSave: (
    next: Partial<Omit<AppPreferences, "hard_max_upload_mb">>
  ) => Promise<void>;
}

const DEFAULTS = {
  max_pdf_upload_mb: 250,
  max_pdf_merge_files: 20,
  max_image_upload_mb: 250,
  max_image_batch_files: 50,
  image_parallel_chunk: 4,
};

export function PreferencesPanel({
  preferences,
  onSave,
}: PreferencesPanelProps) {
  const [pdfMb, setPdfMb] = useState<string>(String(preferences.max_pdf_upload_mb));
  const [pdfMergeCount, setPdfMergeCount] = useState<string>(
    String(preferences.max_pdf_merge_files)
  );
  const [imgMb, setImgMb] = useState<string>(
    String(preferences.max_image_upload_mb)
  );
  const [imgFiles, setImgFiles] = useState<string>(
    String(preferences.max_image_batch_files)
  );
  const [imgChunk, setImgChunk] = useState<string>(
    String(preferences.image_parallel_chunk)
  );

  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const parsedPdfMb = Number.parseInt(pdfMb, 10) || 0;
  const parsedImgMb = Number.parseInt(imgMb, 10) || 0;
  const parsedChunk = Number.parseInt(imgChunk, 10) || 0;

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      await onSave({
        max_pdf_upload_mb: Number.parseInt(pdfMb, 10),
        max_pdf_merge_files: Number.parseInt(pdfMergeCount, 10),
        max_image_upload_mb: Number.parseInt(imgMb, 10),
        max_image_batch_files: Number.parseInt(imgFiles, 10),
        image_parallel_chunk: Number.parseInt(imgChunk, 10),
      });
      setNotice("Configuration saved and active immediately (no restart needed).");
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed saving configuration."
      );
    } finally {
      setSaving(false);
    }
  }

  async function handleRestoreDefaults() {
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      await onSave(DEFAULTS);
      setPdfMb(String(DEFAULTS.max_pdf_upload_mb));
      setPdfMergeCount(String(DEFAULTS.max_pdf_merge_files));
      setImgMb(String(DEFAULTS.max_image_upload_mb));
      setImgFiles(String(DEFAULTS.max_image_batch_files));
      setImgChunk(String(DEFAULTS.image_parallel_chunk));
      setNotice("Restored recommended default limits.");
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed restoring defaults."
      );
    } finally {
      setSaving(false);
    }
  }

  return (
    <section
      aria-labelledby="configure-heading"
      className="wb-panel p-4 sm:p-5 space-y-4"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 id="configure-heading" className="text-base font-semibold">
            Configure Limits &amp; Memory Guardrails
          </h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Adjust local upload caps and parallelism without restarting DevBox.
            Hard local safety ceiling: {preferences.hard_max_upload_mb} MiB.
          </p>
        </div>
        <button
          type="button"
          disabled={saving}
          onClick={() => void handleRestoreDefaults()}
          className="wb-btn-secondary text-xs min-h-[44px]"
        >
          Restore Defaults
        </button>
      </div>

      <form onSubmit={handleSubmit} className="space-y-4">
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
          {/* PDF Utilities Group */}
          <div
            className="rounded-[4px] border p-3.5 space-y-3"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <h3 className="text-xs font-semibold uppercase tracking-wider">
              PDF Utilities &amp; Page Organizer
            </h3>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="block space-y-1">
                <span className="text-xs font-medium">
                  Max PDF Upload (10..{preferences.hard_max_upload_mb} MiB)
                </span>
                <input
                  type="number"
                  min={10}
                  max={preferences.hard_max_upload_mb}
                  value={pdfMb}
                  onChange={(e) => setPdfMb(e.target.value)}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </label>

              <label className="block space-y-1">
                <span className="text-xs font-medium">
                  Max Merge Files (2..50)
                </span>
                <input
                  type="number"
                  min={2}
                  max={50}
                  value={pdfMergeCount}
                  onChange={(e) => setPdfMergeCount(e.target.value)}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </label>
            </div>

            <div
              className="rounded-[4px] border p-2.5 text-xs space-y-1"
              style={{
                borderColor:
                  parsedPdfMb > 512
                    ? "var(--status-warn)"
                    : "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              <p className="font-medium" style={{ color: "var(--text-primary)" }}>
                RAM Consideration &amp; Alternative:
              </p>
              <p>
                In-memory PDF parsing (lopdf) typically uses 3x to 5x the input
                file size in RAM during merge or organize.
                {parsedPdfMb > 512
                  ? " Warning: values above 512 MiB can consume 2+ GB of RAM on image-heavy scans."
                  : ""}
              </p>
              <p>
                Alternative for multi-GB scans: split large PDFs into smaller
                chapters first or compress images before merging.
              </p>
            </div>
          </div>

          {/* Image Converter Group */}
          <div
            className="rounded-[4px] border p-3.5 space-y-3"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <h3 className="text-xs font-semibold uppercase tracking-wider">
              Batch Image Converter &amp; EXIF Stripper
            </h3>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <label className="block space-y-1">
                <span className="text-xs font-medium">
                  Max Batch (10..{preferences.hard_max_upload_mb} MiB)
                </span>
                <input
                  type="number"
                  min={10}
                  max={preferences.hard_max_upload_mb}
                  value={imgMb}
                  onChange={(e) => setImgMb(e.target.value)}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </label>

              <label className="block space-y-1">
                <span className="text-xs font-medium">
                  Max Files (5..200)
                </span>
                <input
                  type="number"
                  min={5}
                  max={200}
                  value={imgFiles}
                  onChange={(e) => setImgFiles(e.target.value)}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </label>

              <label className="block space-y-1">
                <span className="text-xs font-medium">
                  Parallel Chunk (1..16)
                </span>
                <input
                  type="number"
                  min={1}
                  max={16}
                  value={imgChunk}
                  onChange={(e) => setImgChunk(e.target.value)}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </label>
            </div>

            <div
              className="rounded-[4px] border p-2.5 text-xs space-y-1"
              style={{
                borderColor:
                  parsedImgMb > 512 || parsedChunk > 8
                    ? "var(--status-warn)"
                    : "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              <p className="font-medium" style={{ color: "var(--text-primary)" }}>
                RAM Consideration &amp; Alternative:
              </p>
              <p>
                Compressed JPEG/PNG files expand 10x to 30x when decoded into
                raw RGBA pixels. Parallel Chunk caps how many photos are decoded
                at once to prevent out-of-memory spikes.
                {parsedChunk > 8
                  ? " Warning: chunk > 8 on 24MP+ camera photos can spike RAM rapidly."
                  : ""}
              </p>
              <p>
                Alternative for hundreds of RAW/camera photos: keep Parallel
                Chunk at 2 to 4, or process folders in batches of 50 images.
              </p>
            </div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <button
            type="submit"
            disabled={saving}
            className="wb-btn-primary min-h-[44px]"
          >
            {saving ? "Saving..." : "Save Configuration"}
          </button>

          {notice && (
            <span
              role="status"
              className="font-mono text-xs"
              style={{ color: "var(--status-ok)" }}
            >
              {notice}
            </span>
          )}
          {error && (
            <span
              role="alert"
              className="font-mono text-xs"
              style={{ color: "var(--status-err)" }}
            >
              {error}
            </span>
          )}
        </div>
      </form>
    </section>
  );
}
