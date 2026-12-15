import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { fetchAppPreferences, processImagesBatch } from "../../lib/api";
import type {
  AppPreferences,
  BatchImagesResponse,
  OutputImageFormat,
} from "../../lib/types";
import { PixelCodePanel } from "./PixelCodePanel";
import { VectorizePanel } from "./VectorizePanel";

type ImagesSubTab = "batch" | "vectorize" | "pixel-code";

const IMAGE_TABS: Array<{ id: ImagesSubTab; label: string }> = [
  { id: "batch", label: "Batch Convert & EXIF" },
  { id: "vectorize", label: "Enhance & Vectorize (HD -> SVG)" },
  { id: "pixel-code", label: "Pixel-to-Code" },
];

const DEFAULT_MAX_FILES = 50;
const DEFAULT_MAX_MB = 250;

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatSavings(originalBytes: number, outputBytes: number): string {
  if (originalBytes <= 0) return "0%";
  const delta = originalBytes - outputBytes;
  const pct = Math.abs((delta / originalBytes) * 100).toFixed(1);
  if (delta >= 0) {
    return `-${pct}% saved (${formatBytes(delta)})`;
  }
  return `+${pct}% larger (${formatBytes(Math.abs(delta))})`;
}

export function ImageToolsPage() {
  const [subTab, setSubTab] = useState<ImagesSubTab>("batch");
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [selectedFiles, setSelectedFiles] = useState<File[]>([]);
  const [format, setFormat] = useState<OutputImageFormat>("webp");
  const [quality, setQuality] = useState<number>(85);
  const [maxWidthInput, setMaxWidthInput] = useState<string>("");
  const [maxHeightInput, setMaxHeightInput] = useState<string>("");
  const [prefs, setPrefs] = useState<AppPreferences | null>(null);
  const [dropActive, setDropActive] = useState<boolean>(false);
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<BatchImagesResponse | null>(null);

  useEffect(() => {
    let active = true;
    fetchAppPreferences()
      .then((res) => {
        if (active) setPrefs(res);
      })
      .catch(() => {
        // Fall back to defaults
      });
    return () => {
      active = false;
    };
  }, []);

  const maxFiles = prefs?.max_image_batch_files ?? DEFAULT_MAX_FILES;
  const maxMb = prefs?.max_image_upload_mb ?? DEFAULT_MAX_MB;
  const maxTotalBytes = maxMb * 1024 * 1024;

  const totalSelectedBytes = selectedFiles.reduce((acc, f) => acc + f.size, 0);

  function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
    const fileList = event.target.files ? Array.from(event.target.files) : [];
    setSelectedFiles(fileList);
    if (error) setError(null);
  }

  function handleClearFiles() {
    setSelectedFiles([]);
    setResult(null);
    setError(null);
    if (fileInputRef.current) {
      fileInputRef.current.value = "";
    }
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (selectedFiles.length === 0) {
      setError("Select at least one PNG, JPEG, or WebP image before processing.");
      return;
    }
    if (selectedFiles.length > maxFiles) {
      setError(
        `You selected ${selectedFiles.length} files. Current maximum per batch is ${maxFiles} (adjustable in System & Tools -> Configure).`
      );
      return;
    }
    if (totalSelectedBytes > maxTotalBytes) {
      setError(
        `Total batch size exceeds the ${maxMb} MiB limit (adjustable in System & Tools -> Configure).`
      );
      return;
    }

    const parsedMaxWidth = maxWidthInput.trim()
      ? Number.parseInt(maxWidthInput.trim(), 10)
      : undefined;
    const parsedMaxHeight = maxHeightInput.trim()
      ? Number.parseInt(maxHeightInput.trim(), 10)
      : undefined;

    if (
      parsedMaxWidth !== undefined &&
      (!Number.isFinite(parsedMaxWidth) || parsedMaxWidth < 16 || parsedMaxWidth > 16384)
    ) {
      setError("Max width must be between 16 and 16384 px.");
      return;
    }
    if (
      parsedMaxHeight !== undefined &&
      (!Number.isFinite(parsedMaxHeight) || parsedMaxHeight < 16 || parsedMaxHeight > 16384)
    ) {
      setError("Max height must be between 16 and 16384 px.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const response = await processImagesBatch(selectedFiles, {
        format,
        quality,
        maxWidth: parsedMaxWidth,
        maxHeight: parsedMaxHeight,
      });
      setResult(response);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to process selected images."
      );
      setResult(null);
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          Image Workbench
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Batch convert &amp; strip EXIF, trace raster images into scalable SVG vector code (vtracer), or export pixel-art code for web and embedded displays.
        </p>
      </div>

      <div
        role="tablist"
        aria-label="Image workbench tools"
        className="flex flex-wrap gap-2 border-b pb-3"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        {IMAGE_TABS.map((tab) => {
          const active = subTab === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setSubTab(tab.id)}
              className="min-h-[44px] rounded-[4px] border px-4 py-2 text-sm font-medium cursor-pointer"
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
              {tab.label}
            </button>
          );
        })}
      </div>

      {subTab === "vectorize" && <VectorizePanel />}
      {subTab === "pixel-code" && <PixelCodePanel />}

      {subTab === "batch" && (
      <div className="space-y-5">
      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div
          onDragOver={(e) => {
            e.preventDefault();
            if (!dropActive) setDropActive(true);
          }}
          onDragLeave={() => setDropActive(false)}
          onDrop={(e) => {
            e.preventDefault();
            setDropActive(false);
            const dropped = Array.from(e.dataTransfer.files).filter((f) =>
              ["image/png", "image/jpeg", "image/webp"].includes(f.type) ||
              /\.(png|jpe?g|webp)$/i.test(f.name)
            );
            if (dropped.length > 0) {
              setSelectedFiles((prev) => [...prev, ...dropped]);
              setError(null);
            }
          }}
          className="rounded-[4px] border p-3.5 space-y-3 transition-[border-color]"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: dropActive
              ? "var(--accent-primary)"
              : "var(--border-default)",
            outline: dropActive ? "2px dashed var(--accent-primary)" : undefined,
          }}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <label
              htmlFor="batch-image-files"
              className="text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Drop or select image files (max {maxFiles} files, {maxMb} MiB total, PNG/JPEG/WebP)
            </label>
            {selectedFiles.length > 0 && (
              <button
                type="button"
                onClick={handleClearFiles}
                className="wb-btn-secondary min-h-[44px] px-3 py-1.5 text-xs"
              >
                Clear selection
              </button>
            )}
          </div>

          <input
            ref={fileInputRef}
            id="batch-image-files"
            type="file"
            multiple
            accept="image/png,image/jpeg,image/webp"
            onChange={handleFileChange}
            className="block w-full text-sm file:mr-3 file:min-h-[44px] file:rounded-[4px] file:border file:px-3 file:py-2 file:font-medium file:cursor-pointer"
          />

          {selectedFiles.length > 0 ? (
            <div className="space-y-1.5">
              <p className="text-xs font-mono tabular-nums" style={{ color: "var(--text-secondary)" }}>
                {selectedFiles.length} {selectedFiles.length === 1 ? "file" : "files"} queued ({formatBytes(totalSelectedBytes)})
              </p>
              <div className="flex flex-wrap gap-1.5">
                {selectedFiles.map((file, idx) => (
                  <span
                    key={`${file.name}-${idx}`}
                    className="rounded-[2px] border px-2 py-0.5 font-mono text-xs"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-default)",
                      color: "var(--text-primary)",
                    }}
                  >
                    {file.name} ({formatBytes(file.size)})
                  </span>
                ))}
              </div>
            </div>
          ) : (
            <p className="text-xs" style={{ color: "var(--text-muted)" }}>
              Single files download directly; batches of 2 or more bundle into devbox-images.zip.
            </p>
          )}
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
          <div className="space-y-1.5">
            <label
              htmlFor="image-format"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Output format
            </label>
            <select
              id="image-format"
              value={format}
              onChange={(e) => setFormat(e.target.value as OutputImageFormat)}
              className="wb-input min-h-[44px] w-full px-3 py-2 text-sm"
            >
              <option value="webp">WebP (lossless)</option>
              <option value="jpg">JPEG (lossy)</option>
              <option value="png">PNG (lossless)</option>
              <option value="keep">Keep original format</option>
            </select>
          </div>

          <div className="space-y-1.5">
            <label
              htmlFor="image-quality"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              JPEG quality (1 to 100)
            </label>
            <input
              id="image-quality"
              type="number"
              min={1}
              max={100}
              value={quality}
              onChange={(e) => {
                const val = Number.parseInt(e.target.value, 10);
                setQuality(Number.isFinite(val) ? val : 85);
              }}
              className="wb-input min-h-[44px] w-full px-3 py-2 font-mono text-sm tabular-nums"
            />
          </div>

          <div className="space-y-1.5">
            <label
              htmlFor="image-max-width"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Max width (px, optional)
            </label>
            <input
              id="image-max-width"
              type="number"
              min={16}
              max={16384}
              placeholder="Original"
              value={maxWidthInput}
              onChange={(e) => setMaxWidthInput(e.target.value)}
              className="wb-input min-h-[44px] w-full px-3 py-2 font-mono text-sm tabular-nums"
            />
          </div>

          <div className="space-y-1.5">
            <label
              htmlFor="image-max-height"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Max height (px, optional)
            </label>
            <input
              id="image-max-height"
              type="number"
              min={16}
              max={16384}
              placeholder="Original"
              value={maxHeightInput}
              onChange={(e) => setMaxHeightInput(e.target.value)}
              className="wb-input min-h-[44px] w-full px-3 py-2 font-mono text-sm tabular-nums"
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
          <div className="flex items-center gap-2">
            <StatusTag tone="neutral" label="AUTO EXIF STRIP" />
            <span className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Re-encoding drops camera EXIF and GPS tags automatically.
            </span>
          </div>

          <button
            type="submit"
            disabled={loading}
            className="wb-btn-primary min-h-[44px] px-4 py-2 text-sm"
          >
            {loading ? "Processing batch..." : "Process Images"}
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

      {!result && !loading && (
        <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          No processed batch yet. Choose up to 20 images above and click Process Images to convert, resize, and strip EXIF metadata.
        </section>
      )}

      {result && (
        <section className="wb-panel p-4 sm:p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b pb-4" style={{ borderColor: "var(--border-subtle)" }}>
            <div className="space-y-1">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-semibold">Batch Output Ready</h2>
                <StatusTag
                  tone="ok"
                  label={result.is_zip ? "ZIP ARCHIVE" : "SINGLE FILE"}
                />
                <StatusTag tone="ok" label="EXIF STRIPPED" />
              </div>
              <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                {result.file_count} {result.file_count === 1 ? "image" : "images"} | {formatBytes(result.total_original_bytes)} {"->"} {formatBytes(result.total_output_bytes)} | {formatSavings(result.total_original_bytes, result.total_output_bytes)}
              </p>
            </div>

            <a
              href={result.download_url}
              download={result.download_filename}
              className="wb-btn-primary inline-flex min-h-[44px] items-center px-4 py-2 text-sm no-underline"
            >
              Download {result.download_filename}
            </a>
          </div>

          {!result.is_zip && (
            <div
              className="rounded-[4px] border p-3 flex flex-col items-start gap-2"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-default)",
              }}
            >
              <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Processed image preview
              </span>
              <img
                src={result.download_url}
                alt={`Processed ${result.download_filename}`}
                className="max-h-64 max-w-full rounded-[4px] border object-contain"
                style={{ borderColor: "var(--border-default)" }}
              />
            </div>
          )}

          <div className="hidden md:block overflow-x-auto">
            <table className="w-full border-collapse text-left text-sm">
              <thead>
                <tr
                  className="border-b text-xs uppercase tracking-wider"
                  style={{
                    borderColor: "var(--border-default)",
                    color: "var(--text-secondary)",
                  }}
                >
                  <th className="py-2 pr-3 font-medium">File</th>
                  <th className="py-2 pr-3 font-medium">Format</th>
                  <th className="py-2 pr-3 font-medium">Dimensions</th>
                  <th className="py-2 pr-3 font-medium">Size</th>
                  <th className="py-2 font-medium">Metadata</th>
                </tr>
              </thead>
              <tbody>
                {result.items.map((item, idx) => (
                  <tr
                    key={`${item.output_name}-${idx}`}
                    className="border-b"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <td className="py-2.5 pr-3 font-mono text-xs">
                      <div style={{ color: "var(--text-primary)" }}>{item.output_name}</div>
                      <div style={{ color: "var(--text-muted)" }}>from {item.original_name}</div>
                    </td>
                    <td className="py-2.5 pr-3 font-mono text-xs uppercase">
                      {item.output_format}
                    </td>
                    <td className="py-2.5 pr-3 font-mono text-xs tabular-nums">
                      {item.original_width}x{item.original_height} {"->"} {item.output_width}x{item.output_height}
                    </td>
                    <td className="py-2.5 pr-3 font-mono text-xs tabular-nums">
                      {formatBytes(item.original_bytes)} {"->"} {formatBytes(item.output_bytes)}
                    </td>
                    <td className="py-2.5">
                      <StatusTag
                        tone={item.exif_stripped ? "ok" : "neutral"}
                        label={item.exif_stripped ? "EXIF STRIPPED" : "RAW"}
                      />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="space-y-2.5 md:hidden">
            {result.items.map((item, idx) => (
              <div
                key={`mobile-${item.output_name}-${idx}`}
                className="rounded-[4px] border p-3 space-y-1.5"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-default)",
                }}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="font-mono text-xs font-semibold break-all">
                    {item.output_name}
                  </span>
                  <StatusTag
                    tone={item.exif_stripped ? "ok" : "neutral"}
                    label={item.exif_stripped ? "EXIF STRIPPED" : "RAW"}
                  />
                </div>
                <p className="font-mono text-xs" style={{ color: "var(--text-muted)" }}>
                  Source: {item.original_name} ({item.output_format.toUpperCase()})
                </p>
                <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                  {item.original_width}x{item.original_height} {"->"} {item.output_width}x{item.output_height} | {formatBytes(item.original_bytes)} {"->"} {formatBytes(item.output_bytes)}
                </p>
              </div>
            ))}
          </div>
        </section>
      )}
      </div>
      )}
    </div>
  );
}
