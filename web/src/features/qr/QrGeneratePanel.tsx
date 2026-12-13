import { useEffect, useState, type FormEvent } from "react";
import { generateQrBlob, type QrGenerateResult } from "../../lib/api";
import type { QrEccLevel, QrFormat } from "../../lib/types";

const ECC_OPTIONS: Array<{ value: QrEccLevel; label: string }> = [
  { value: "L", label: "L (7% recovery)" },
  { value: "M", label: "M (15% recovery)" },
  { value: "Q", label: "Q (25% recovery)" },
  { value: "H", label: "H (30% recovery)" },
];

export function QrGeneratePanel() {
  const [text, setText] = useState("");
  const [format, setFormat] = useState<QrFormat>("svg");
  const [ecc, setEcc] = useState<QrEccLevel>("M");
  const [sizePxRaw, setSizePxRaw] = useState("320");
  const [marginRaw, setMarginRaw] = useState("2");
  const [fgHex, setFgHex] = useState("#1C1917");
  const [bgHex, setBgHex] = useState("#FFFFFF");

  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [generated, setGenerated] = useState<QrGenerateResult | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [copiedSvg, setCopiedSvg] = useState(false);

  useEffect(() => {
    return () => {
      if (previewUrl) {
        URL.revokeObjectURL(previewUrl);
      }
    };
  }, [previewUrl]);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = text.trim();
    if (!trimmed) {
      setError("Enter text or a URL to encode into a QR code.");
      return;
    }

    const sizePx = Number.parseInt(sizePxRaw, 10);
    if (Number.isNaN(sizePx) || sizePx < 128 || sizePx > 1024) {
      setError("Size must be between 128 and 1024 px.");
      return;
    }

    const margin = Number.parseInt(marginRaw, 10);
    if (Number.isNaN(margin) || margin < 0 || margin > 16) {
      setError("Margin must be between 0 and 16 modules.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const result = await generateQrBlob({
        text: trimmed,
        format,
        size_px: sizePx,
        ecc,
        fg_hex: fgHex,
        bg_hex: bgHex,
        margin,
      });
      const nextUrl = URL.createObjectURL(result.blob);
      setPreviewUrl(nextUrl);
      setGenerated(result);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to generate QR code."
      );
    } finally {
      setLoading(false);
    }
  }

  function handleDownload() {
    if (!previewUrl || !generated) return;
    const anchor = document.createElement("a");
    anchor.href = previewUrl;
    anchor.download = generated.format === "svg" ? "devbox-qr.svg" : "devbox-qr.png";
    anchor.click();
  }

  async function handleCopySvg() {
    if (!generated?.svgText) return;
    try {
      await navigator.clipboard.writeText(generated.svgText);
      setCopiedSvg(true);
      window.setTimeout(() => setCopiedSvg(false), 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  return (
    <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
      <form
        onSubmit={handleSubmit}
        className="wb-panel p-4 sm:p-5 space-y-4 lg:col-span-7"
        noValidate
      >
        <div>
          <h2 className="text-base font-semibold">Generate QR Code</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Render crisp SVG or PNG QR codes locally in pure Rust with custom sizing and error correction.
          </p>
        </div>

        <div>
          <label
            htmlFor="qr-text-input"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Text or URL payload
          </label>
          <textarea
            id="qr-text-input"
            rows={4}
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              if (error) setError(null);
            }}
            placeholder="https://github.com/tokio-rs/axum"
            className="wb-input w-full font-mono text-sm"
          />
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label
              htmlFor="qr-format"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Output format
            </label>
            <select
              id="qr-format"
              value={format}
              onChange={(e) => setFormat(e.target.value as QrFormat)}
              className="wb-input w-full"
            >
              <option value="svg">SVG (Vector)</option>
              <option value="png">PNG (Raster)</option>
            </select>
          </div>

          <div>
            <label
              htmlFor="qr-ecc"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Error correction
            </label>
            <select
              id="qr-ecc"
              value={ecc}
              onChange={(e) => setEcc(e.target.value as QrEccLevel)}
              className="wb-input w-full"
            >
              {ECC_OPTIONS.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label
              htmlFor="qr-size"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Size (128 to 1024 px)
            </label>
            <input
              id="qr-size"
              type="number"
              min={128}
              max={1024}
              value={sizePxRaw}
              onChange={(e) => setSizePxRaw(e.target.value)}
              className="wb-input w-full font-mono tabular-nums"
            />
          </div>

          <div>
            <label
              htmlFor="qr-margin"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Quiet margin (0 to 16 modules)
            </label>
            <input
              id="qr-margin"
              type="number"
              min={0}
              max={16}
              value={marginRaw}
              onChange={(e) => setMarginRaw(e.target.value)}
              className="wb-input w-full font-mono tabular-nums"
            />
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label
              htmlFor="qr-fg-hex"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Foreground color
            </label>
            <div className="flex items-center gap-2">
              <input
                aria-label="Foreground color picker"
                type="color"
                value={/^#[0-9a-fA-F]{6}$/.test(fgHex) ? fgHex : "#1C1917"}
                onChange={(e) => setFgHex(e.target.value.toUpperCase())}
                className="h-[44px] w-[52px] shrink-0 cursor-pointer rounded-[4px] border p-1"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-default)",
                }}
              />
              <input
                id="qr-fg-hex"
                type="text"
                value={fgHex}
                onChange={(e) => setFgHex(e.target.value)}
                placeholder="#1C1917"
                className="wb-input min-w-0 flex-1 font-mono text-sm"
              />
            </div>
          </div>

          <div>
            <label
              htmlFor="qr-bg-hex"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Background color
            </label>
            <div className="flex items-center gap-2">
              <input
                aria-label="Background color picker"
                type="color"
                value={/^#[0-9a-fA-F]{6}$/.test(bgHex) ? bgHex : "#FFFFFF"}
                onChange={(e) => setBgHex(e.target.value.toUpperCase())}
                className="h-[44px] w-[52px] shrink-0 cursor-pointer rounded-[4px] border p-1"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-default)",
                }}
              />
              <input
                id="qr-bg-hex"
                type="text"
                value={bgHex}
                onChange={(e) => setBgHex(e.target.value)}
                placeholder="#FFFFFF"
                className="wb-input min-w-0 flex-1 font-mono text-sm"
              />
            </div>
          </div>
        </div>

        <div className="flex flex-wrap gap-2">
          <button type="submit" disabled={loading} className="wb-btn-primary">
            {loading ? "Generating QR..." : "Generate QR"}
          </button>
          <button
            type="button"
            disabled={loading}
            onClick={() => {
              setText("");
              setPreviewUrl(null);
              setGenerated(null);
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

      <section
        aria-label="QR code preview"
        className="wb-panel p-4 sm:p-5 flex flex-col justify-between gap-4 lg:col-span-5"
      >
        <div>
          <h2 className="text-base font-semibold">Preview</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Inspect output before downloading or copying.
          </p>
        </div>

        {!previewUrl || !generated ? (
          <div
            className="flex min-h-[240px] items-center justify-center rounded-[4px] border p-5 text-center text-sm"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-secondary)",
            }}
          >
            Enter text or a URL and click Generate QR to render an SVG or PNG code.
          </div>
        ) : (
          <>
            <div
              className="flex items-center justify-center rounded-[4px] border p-4"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <img
                src={previewUrl}
                alt="Generated QR code"
                className="max-w-full h-auto"
                style={{ maxHeight: "340px" }}
              />
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={handleDownload}
                className="wb-btn-primary"
              >
                {generated.format === "svg" ? "Download SVG" : "Download PNG"}
              </button>
              {generated.svgText && (
                <button
                  type="button"
                  onClick={handleCopySvg}
                  className="wb-btn-secondary"
                >
                  {copiedSvg ? "Copied SVG" : "Copy SVG"}
                </button>
              )}
            </div>
          </>
        )}
      </section>
    </div>
  );
}
