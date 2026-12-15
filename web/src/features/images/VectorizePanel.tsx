import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  fetchImageCapabilities,
  refineSvgWithAi,
  vectorizeImage,
} from "../../lib/api";
import type {
  ImageCapabilities,
  RefineSvgResponse,
  SvgRefineMode,
  VectorizePreset,
  VectorizeResponse,
} from "../../lib/types";

const PRESETS: Array<{ id: VectorizePreset; label: string; detail: string }> = [
  { id: "logo", label: "Logo / Icon", detail: "Clean curves, balanced colors" },
  { id: "poster", label: "Poster / Illustration", detail: "High color precision" },
  { id: "binary", label: "Binary (B&W)", detail: "Sharp monochrome silhouette" },
  { id: "photo", label: "Photo / Complex", detail: "Heavy smoothing for gradients" },
];

async function createDemoLogoPngFile(): Promise<File> {
  const canvas = document.createElement("canvas");
  canvas.width = 240;
  canvas.height = 240;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    ctx.fillStyle = "#faf9f5";
    ctx.fillRect(0, 0, 240, 240);

    // Outer dark slate badge
    ctx.fillStyle = "#1c1917";
    ctx.beginPath();
    ctx.roundRect(24, 24, 192, 192, 28);
    ctx.fill();

    // Inner burnt-sienna diamond
    ctx.fillStyle = "#c2410c";
    ctx.beginPath();
    ctx.moveTo(120, 48);
    ctx.lineTo(192, 120);
    ctx.lineTo(120, 192);
    ctx.lineTo(48, 120);
    ctx.closePath();
    ctx.fill();

    // Center cream circle
    ctx.fillStyle = "#faf9f5";
    ctx.beginPath();
    ctx.arc(120, 120, 32, 0, Math.PI * 2);
    ctx.fill();
  }

  const blob = await new Promise<Blob>((resolve) => {
    canvas.toBlob((b) => resolve(b ?? new Blob()), "image/png");
  });
  return new File([blob], "demo-workbench-logo.png", { type: "image/png" });
}

export function VectorizePanel() {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [caps, setCaps] = useState<ImageCapabilities | null>(null);
  const [file, setFile] = useState<File | null>(null);
  const [dropActive, setDropActive] = useState(false);

  const [preset, setPreset] = useState<VectorizePreset>("logo");
  const [colorPrecision, setColorPrecision] = useState<number>(6);
  const [filterSpeckle, setFilterSpeckle] = useState<number>(4);
  const [maxTraceDim, setMaxTraceDim] = useState<number>(1024);

  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<VectorizeResponse | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // Opt-in AI SVG Refine state
  const [aiMode, setAiMode] = useState<SvgRefineMode>("cleanup");
  const [aiInstruction, setAiInstruction] = useState<string>("");
  const [aiBusy, setAiBusy] = useState(false);
  const [aiResult, setAiResult] = useState<RefineSvgResponse | null>(null);
  const [aiError, setAiError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    fetchImageCapabilities()
      .then((res) => {
        if (active) setCaps(res);
      })
      .catch(() => {
        // Non-fatal
      });
    return () => {
      active = false;
    };
  }, []);

  const sourcePreviewUrl = useMemo(() => {
    if (!file) return null;
    return URL.createObjectURL(file);
  }, [file]);

  useEffect(() => {
    return () => {
      if (sourcePreviewUrl) URL.revokeObjectURL(sourcePreviewUrl);
    };
  }, [sourcePreviewUrl]);

  const svgPreviewUrl = useMemo(() => {
    if (!result?.svg) return null;
    const blob = new Blob([result.svg], { type: "image/svg+xml;charset=utf-8" });
    return URL.createObjectURL(blob);
  }, [result?.svg]);

  useEffect(() => {
    return () => {
      if (svgPreviewUrl) URL.revokeObjectURL(svgPreviewUrl);
    };
  }, [svgPreviewUrl]);

  const refinedSvgPreviewUrl = useMemo(() => {
    if (!aiResult?.output || !aiResult.output.trim().startsWith("<svg")) {
      return null;
    }
    const blob = new Blob([aiResult.output], {
      type: "image/svg+xml;charset=utf-8",
    });
    return URL.createObjectURL(blob);
  }, [aiResult?.output]);

  useEffect(() => {
    return () => {
      if (refinedSvgPreviewUrl) URL.revokeObjectURL(refinedSvgPreviewUrl);
    };
  }, [refinedSvgPreviewUrl]);

  async function copyText(id: string, text: string) {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(id);
      window.setTimeout(() => setCopiedId(null), 1500);
    } catch {
      // Ignore clipboard failures in headless browsers
    }
  }

  async function handleLoadDemo() {
    const demo = await createDemoLogoPngFile();
    setFile(demo);
    setResult(null);
    setAiResult(null);
    setError(null);
    setAiError(null);
  }

  function handleClear() {
    setFile(null);
    setResult(null);
    setAiResult(null);
    setError(null);
    setAiError(null);
    if (fileInputRef.current) fileInputRef.current.value = "";
  }

  async function handleVectorize(e: FormEvent) {
    e.preventDefault();
    if (!file) {
      setError("Drop or select a PNG, JPEG, or WebP image first.");
      return;
    }
    setBusy(true);
    setError(null);
    setAiResult(null);
    setAiError(null);
    try {
      const res = await vectorizeImage(file, {
        preset,
        colorPrecision,
        filterSpeckle,
        maxTraceDim,
      });
      setResult(res);
    } catch (err) {
      setResult(null);
      setError(err instanceof Error ? err.message : "Vectorization failed.");
    } finally {
      setBusy(false);
    }
  }

  async function handleRefineAi(e: FormEvent) {
    e.preventDefault();
    if (!result?.svg) return;
    setAiBusy(true);
    setAiError(null);
    try {
      const res = await refineSvgWithAi({
        svg: result.svg,
        mode: aiMode,
        instruction: aiMode === "custom" ? aiInstruction : undefined,
      });
      setAiResult(res);
    } catch (err) {
      setAiResult(null);
      setAiError(
        err instanceof Error ? err.message : "AI SVG refinement failed."
      );
    } finally {
      setAiBusy(false);
    }
  }

  return (
    <div className="space-y-5">
      <section className="wb-panel p-4 sm:p-5 space-y-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <StatusTag tone="ok" label="PURE RUST VTRACER" />
          <StatusTag tone="neutral" label="OFFLINE SVG <PATH>" />
          <StatusTag
            tone={caps && caps.ai_backend !== "none" ? "ok" : "neutral"}
            label={`AI REFINE: ${caps ? caps.ai_backend.toUpperCase() : "..."}`}
          />
        </div>
        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
          Trace logos, icons, illustrations, and diagrams into clean scalable SVG vector code locally in Rust, then optionally refine or convert to React TSX using your configured AI Layer.
        </p>
      </section>

      <form onSubmit={handleVectorize} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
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
              htmlFor="vectorize-image-file"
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
                Load Demo Logo PNG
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
            id="vectorize-image-file"
            type="file"
            accept="image/png,image/jpeg,image/webp"
            onChange={(e) => {
              const f = e.target.files?.[0] ?? null;
              setFile(f);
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
            Tracing preset
          </span>
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4">
            {PRESETS.map((p) => {
              const active = preset === p.id;
              return (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => setPreset(p.id)}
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
                  <div className="text-sm font-semibold">{p.label}</div>
                  <div className="text-xs opacity-85">{p.detail}</div>
                </button>
              );
            })}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <label className="block space-y-1">
            <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Color precision (1..8)
            </span>
            <input
              type="number"
              min={1}
              max={8}
              value={colorPrecision}
              onChange={(e) => setColorPrecision(Number(e.target.value) || 6)}
              className="wb-input w-full font-mono text-sm min-h-[44px]"
            />
          </label>

          <label className="block space-y-1">
            <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Filter speckle noise (0..64)
            </span>
            <input
              type="number"
              min={0}
              max={64}
              value={filterSpeckle}
              onChange={(e) => setFilterSpeckle(Number(e.target.value) || 0)}
              className="wb-input w-full font-mono text-sm min-h-[44px]"
            />
          </label>

          <label className="block space-y-1">
            <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Max trace dimension (256..2048 px)
            </span>
            <input
              type="number"
              min={256}
              max={2048}
              value={maxTraceDim}
              onChange={(e) => setMaxTraceDim(Number(e.target.value) || 1024)}
              className="wb-input w-full font-mono text-sm min-h-[44px]"
            />
          </label>
        </div>

        <div className="flex justify-end">
          <button
            type="submit"
            disabled={busy}
            className="wb-btn-primary min-h-[44px]"
          >
            {busy ? "Tracing SVG..." : "Vectorize to SVG"}
          </button>
        </div>

        {error && (
          <p role="alert" className="text-sm" style={{ color: "var(--status-err)" }}>
            {error}
          </p>
        )}
      </form>

      {result && (
        <div className="space-y-5">
          <section className="wb-panel p-4 sm:p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="font-mono text-xs tabular-nums space-y-0.5">
                <div className="font-semibold text-sm">
                  {result.download_filename}
                </div>
                <div style={{ color: "var(--text-secondary)" }}>
                  {result.traced_width}x{result.traced_height} | {result.path_count}{" "}
                  paths | {(result.byte_size / 1024).toFixed(1)} KB |{" "}
                  {result.duration_ms} ms
                </div>
              </div>
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => void copyText("raw_svg", result.svg)}
                  className="wb-btn-secondary text-xs min-h-[44px]"
                >
                  {copiedId === "raw_svg" ? "Copied" : "Copy SVG Code"}
                </button>
                <a
                  href={result.download_url}
                  download={result.download_filename}
                  className="wb-btn-primary inline-flex items-center justify-center text-xs min-h-[44px]"
                >
                  Download .svg
                </a>
              </div>
            </div>

            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
              <div
                className="rounded-[4px] border p-3 space-y-2"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <span className="font-mono text-xs uppercase" style={{ color: "var(--text-secondary)" }}>
                  Original Raster ({result.source_width}x{result.source_height})
                </span>
                {sourcePreviewUrl && (
                  <div className="flex h-56 items-center justify-center overflow-hidden rounded-[4px] border p-2" style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}>
                    <img
                      src={sourcePreviewUrl}
                      alt="Original source raster"
                      className="max-h-full max-w-full object-contain"
                    />
                  </div>
                )}
              </div>

              <div
                className="rounded-[4px] border p-3 space-y-2"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <span className="font-mono text-xs uppercase" style={{ color: "var(--text-secondary)" }}>
                  Traced Vector SVG ({result.path_count} paths)
                </span>
                {svgPreviewUrl && (
                  <div className="flex h-56 items-center justify-center overflow-hidden rounded-[4px] border p-2" style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}>
                    <img
                      src={svgPreviewUrl}
                      alt="Traced SVG preview"
                      className="max-h-full max-w-full object-contain"
                    />
                  </div>
                )}
              </div>
            </div>

            <details className="rounded-[4px] border p-3" style={{ borderColor: "var(--border-subtle)" }}>
              <summary className="cursor-pointer font-mono text-xs font-medium min-h-[44px] flex items-center">
                View raw SVG markup ({result.svg.length.toLocaleString()} chars)
              </summary>
              <pre
                className="mt-2 max-h-64 overflow-auto whitespace-pre-wrap break-all rounded-[4px] border p-3 font-mono text-xs"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {result.svg.slice(0, 24000)}
                {result.svg.length > 24000
                  ? "\n... (truncated in preview; use Copy SVG Code or Download .svg for full file)"
                  : ""}
              </pre>
            </details>
          </section>

          {/* Opt-in AI SVG Refinement */}
          <form onSubmit={handleRefineAi} className="wb-panel p-4 sm:p-5 space-y-4">
            <div>
              <h3 className="text-sm font-semibold uppercase tracking-wide">
                Optional: Refine or Edit SVG with AI Layer
              </h3>
              <p className="mt-0.5 text-xs" style={{ color: "var(--text-secondary)" }}>
                Send the traced SVG code (max 128 KiB) to your configured AI backend (#ai) to clean paths, convert to a React TSX component, or apply custom color/shape edits.
              </p>
            </div>

            <div className="flex flex-wrap gap-2">
              {(
                [
                  { id: "cleanup", label: "Clean & Optimize SVG" },
                  { id: "react_tsx", label: "Convert to React TSX" },
                  { id: "custom", label: "Custom Edit Instruction" },
                ] as Array<{ id: SvgRefineMode; label: string }>
              ).map((m) => {
                const active = aiMode === m.id;
                return (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => setAiMode(m.id)}
                    className="min-h-[44px] rounded-[4px] border px-3 py-2 text-xs font-mono cursor-pointer"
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
                    {m.label}
                  </button>
                );
              })}
            </div>

            {aiMode === "custom" && (
              <input
                type="text"
                value={aiInstruction}
                onChange={(e) => setAiInstruction(e.target.value)}
                placeholder="e.g. Change orange accent fill to navy blue #1e3a8a"
                aria-label="Custom SVG edit instruction"
                className="wb-input w-full text-sm min-h-[44px]"
              />
            )}

            <button
              type="submit"
              disabled={aiBusy}
              className="wb-btn-primary min-h-[44px]"
            >
              {aiBusy ? "Refining with AI..." : "Run AI SVG Refine"}
            </button>

            {aiError && (
              <p role="alert" className="text-sm" style={{ color: "var(--status-err)" }}>
                {aiError}
              </p>
            )}

            {aiResult && (
              <div className="space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-xs tabular-nums">
                  <span style={{ color: "var(--text-secondary)" }}>
                    {aiResult.provider} ({aiResult.model}) | {aiResult.latency_ms} ms |{" "}
                    {(aiResult.output_bytes / 1024).toFixed(1)} KB
                  </span>
                  <button
                    type="button"
                    onClick={() => void copyText("ai_svg", aiResult.output)}
                    className="wb-btn-secondary text-xs min-h-[44px]"
                  >
                    {copiedId === "ai_svg" ? "Copied" : "Copy Refined Code"}
                  </button>
                </div>

                {refinedSvgPreviewUrl && (
                  <div className="flex h-48 items-center justify-center overflow-hidden rounded-[4px] border p-2" style={{ backgroundColor: "var(--bg-elevated)", borderColor: "var(--border-subtle)" }}>
                    <img
                      src={refinedSvgPreviewUrl}
                      alt="AI refined SVG preview"
                      className="max-h-full max-w-full object-contain"
                    />
                  </div>
                )}

                <pre
                  className="max-h-72 overflow-auto whitespace-pre-wrap break-all rounded-[4px] border p-3 font-mono text-xs"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  {aiResult.output}
                </pre>
              </div>
            )}
          </form>
        </div>
      )}
    </div>
  );
}
