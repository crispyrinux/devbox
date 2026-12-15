import { useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { convertImageToPixelCode } from "../../lib/api";
import type {
  PixelCodeFormat,
  PixelCodeResponse,
  PixelResizeFilter,
} from "../../lib/types";

const FORMATS: Array<{ id: PixelCodeFormat; label: string; detail: string }> = [
  { id: "svg_rect_rle", label: "SVG <rect> RLE", detail: "Horizontal run-length SVG grid" },
  { id: "css_box_shadow", label: "CSS box-shadow", detail: "Pure CSS pixel art sprite" },
  { id: "c_oled_1bit", label: "C OLED 1-bit", detail: "ESP32 / Arduino SSD1306 PROGMEM" },
  { id: "c_rgb565", label: "C RGB565", detail: "16-bit TFT LCD uint16_t array" },
  { id: "rust_rgba", label: "Rust RGBA", detail: "const &[u8] RGBA slice" },
  { id: "data_uri", label: "Base64 Data URI", detail: "HTML <img> & CSS url() embed" },
];

async function createDemoSpritePngFile(): Promise<File> {
  const canvas = document.createElement("canvas");
  canvas.width = 16;
  canvas.height = 16;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    const pattern = [
      "................",
      "....########....",
      "..##oooooooo##..",
      ".#ooWWWWWWWWoo#.",
      ".#oWooooooooWo#.",
      "#ooWooo##oooWoo#",
      "#ooWooo##oooWoo#",
      "#ooWooooooooWoo#",
      "#ooWooo##oooWoo#",
      "#ooWooo##oooWoo#",
      ".#oWooooooooWo#.",
      ".#ooWWWWWWWWoo#.",
      "..##oooooooo##..",
      "....########....",
      "................",
      "................",
    ];
    for (let y = 0; y < 16; y++) {
      for (let x = 0; x < 16; x++) {
        const ch = pattern[y][x];
        if (ch === "#") ctx.fillStyle = "#1c1917";
        else if (ch === "o") ctx.fillStyle = "#c2410c";
        else if (ch === "W") ctx.fillStyle = "#faf9f5";
        else continue;
        ctx.fillRect(x, y, 1, 1);
      }
    }
  }
  const blob = await new Promise<Blob>((resolve) => {
    canvas.toBlob((b) => resolve(b ?? new Blob()), "image/png");
  });
  return new File([blob], "demo-sprite-16x16.png", { type: "image/png" });
}

export function PixelCodePanel() {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [file, setFile] = useState<File | null>(null);
  const [dropActive, setDropActive] = useState(false);

  const [format, setFormat] = useState<PixelCodeFormat>("svg_rect_rle");
  const [targetWidth, setTargetWidth] = useState<number>(32);
  const [pixelSizePx, setPixelSizePx] = useState<number>(8);
  const [filter, setFilter] = useState<PixelResizeFilter>("nearest");
  const [invert1Bit, setInvert1Bit] = useState<boolean>(false);

  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<PixelCodeResponse | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  async function handleLoadDemo() {
    const demo = await createDemoSpritePngFile();
    setFile(demo);
    setTargetWidth(16);
    setResult(null);
    setError(null);
  }

  function handleClear() {
    setFile(null);
    setResult(null);
    setError(null);
    if (fileInputRef.current) fileInputRef.current.value = "";
  }

  async function handleGenerate(e: FormEvent) {
    e.preventDefault();
    if (!file) {
      setError("Drop or select a PNG, JPEG, or WebP image first.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await convertImageToPixelCode(file, {
        format,
        targetWidth,
        pixelSizePx,
        filter,
        invert1Bit,
      });
      setResult(res);
    } catch (err) {
      setResult(null);
      setError(
        err instanceof Error ? err.message : "Pixel-to-Code conversion failed."
      );
    } finally {
      setBusy(false);
    }
  }

  async function handleCopy() {
    if (!result?.code) return;
    try {
      await navigator.clipboard.writeText(result.code);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // Ignore clipboard failures
    }
  }

  return (
    <div className="space-y-5">
      <section className="wb-panel p-4 sm:p-5 space-y-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <StatusTag tone="ok" label="PURE RUST PIXEL ENCODER" />
          <StatusTag tone="neutral" label="8..128 PX SPRITES" />
          <StatusTag tone="neutral" label="WEB + EMBEDDED MCU" />
        </div>
        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
          Convert sprites, icons, and monochrome bitmaps per-pixel into SVG RLE, CSS box-shadow, C/C++ arrays (SSD1306 OLED / RGB565), Rust RGBA slices, or Base64 Data URIs.
        </p>
      </section>

      <form onSubmit={handleGenerate} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div
          onDragOver={(e) => {
            e.preventDefault();
            if (!dropActive) setDropActive(true);
          }}
          onDragLeave={() => setDropActive(false)}
          onDrop={(e) => {
            e.preventDefault();
            setDropActive(false);
            const dropped = Array.from(e.dataTransfer.files).find(
              (f) =>
                ["image/png", "image/jpeg", "image/webp"].includes(f.type) ||
                /\.(png|jpe?g|webp)$/i.test(f.name)
            );
            if (dropped) {
              setFile(dropped);
              setError(null);
            }
          }}
          className="rounded-[4px] border p-3.5 space-y-3"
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
              htmlFor="pixel-code-file"
              className="text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Drop or select image (PNG / JPEG / WebP)
            </label>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => void handleLoadDemo()}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Load Demo Sprite PNG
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
            id="pixel-code-file"
            type="file"
            accept="image/png,image/jpeg,image/webp"
            onChange={(e) => {
              setFile(e.target.files?.[0] ?? null);
              setError(null);
            }}
            className="block w-full text-sm file:mr-3 file:min-h-[44px] file:rounded-[4px] file:border file:px-3 file:py-2 file:font-medium file:cursor-pointer"
          />

          {file && (
            <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
              Selected: {file.name} ({(file.size / 1024).toFixed(1)} KB)
            </p>
          )}
        </div>

        <div className="space-y-2">
          <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            Output code format
          </span>
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
            {FORMATS.map((f) => {
              const active = format === f.id;
              return (
                <button
                  key={f.id}
                  type="button"
                  onClick={() => setFormat(f.id)}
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
                  <div className="text-sm font-semibold">{f.label}</div>
                  <div className="text-xs opacity-85">{f.detail}</div>
                </button>
              );
            })}
          </div>
        </div>

        {format !== "data_uri" && (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <label className="block space-y-1">
              <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Target width (8..128 px)
              </span>
              <input
                type="number"
                min={8}
                max={128}
                value={targetWidth}
                onChange={(e) => setTargetWidth(Number(e.target.value) || 32)}
                className="wb-input w-full font-mono text-sm min-h-[44px]"
              />
            </label>

            <label className="block space-y-1">
              <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Downscale filter
              </span>
              <select
                value={filter}
                onChange={(e) => setFilter(e.target.value as PixelResizeFilter)}
                className="wb-input w-full font-mono text-sm min-h-[44px]"
              >
                <option value="nearest">Nearest (crisp pixel art)</option>
                <option value="lanczos3">Lanczos3 (smooth photos)</option>
              </select>
            </label>

            {format === "css_box_shadow" && (
              <label className="block space-y-1">
                <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  CSS pixel block size (1..24 px)
                </span>
                <input
                  type="number"
                  min={1}
                  max={24}
                  value={pixelSizePx}
                  onChange={(e) => setPixelSizePx(Number(e.target.value) || 8)}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </label>
            )}

            {format === "c_oled_1bit" && (
              <label className="flex items-center gap-2 text-xs font-mono cursor-pointer min-h-[44px] self-end">
                <input
                  type="checkbox"
                  checked={invert1Bit}
                  onChange={(e) => setInvert1Bit(e.target.checked)}
                />
                Invert 1-bit monochrome polarity
              </label>
            )}
          </div>
        )}

        <div className="flex justify-end">
          <button
            type="submit"
            disabled={busy}
            className="wb-btn-primary min-h-[44px]"
          >
            {busy ? "Generating Code..." : "Generate Pixel Code"}
          </button>
        </div>

        {error && (
          <p role="alert" className="text-sm" style={{ color: "var(--status-err)" }}>
            {error}
          </p>
        )}
      </form>

      {result && (
        <section className="wb-panel p-4 sm:p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-xs tabular-nums">
            <span style={{ color: "var(--text-secondary)" }}>
              {result.format} ({result.language}) | {result.output_width}x
              {result.output_height} | {result.element_count} entries |{" "}
              {(result.byte_size / 1024).toFixed(1)} KB
            </span>
            <button
              type="button"
              onClick={() => void handleCopy()}
              className="wb-btn-secondary text-xs min-h-[44px]"
            >
              {copied ? "Copied" : "Copy Code"}
            </button>
          </div>

          <pre
            className="max-h-96 overflow-auto whitespace-pre-wrap break-all rounded-[4px] border p-3 font-mono text-xs"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            {result.code.slice(0, 32000)}
            {result.code.length > 32000
              ? "\n... (truncated in preview; click Copy Code for full output)"
              : ""}
          </pre>
        </section>
      )}
    </div>
  );
}
