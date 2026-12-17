import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { PreprocessStudio } from "./PreprocessStudio";
import {
  cancelJob,
  enqueueImageUpscale,
  fetchImageCapabilities,
  fetchJobById,
  refineSvgWithAi,
  vectorizeImage,
} from "../../lib/api";
import type {
  ImageCapabilities,
  JobRecord,
  PreprocessResponse,
  RefineSvgResponse,
  SvgRefineMode,
  UpscaleModel,
  VectorizePreset,
  VectorizeResponse,
} from "../../lib/types";

const PRESETS: Array<{ id: VectorizePreset; label: string; detail: string }> = [
  { id: "logo", label: "Logo / Icon", detail: "Clean curves, balanced colors" },
  { id: "poster", label: "Poster / Illustration", detail: "High color precision" },
  { id: "binary", label: "Binary (B&W)", detail: "Sharp monochrome silhouette" },
  { id: "photo", label: "Photo / Complex", detail: "Heavy smoothing for gradients" },
];

const UPSCALE_MODELS: Array<{ id: UpscaleModel; label: string; detail: string }> = [
  {
    id: "realesrgan-x4plus-anime",
    label: "x4plus-anime (Logos & Illustrations)",
    detail: "Best sharp edges before SVG tracing (4x)",
  },
  {
    id: "realesrgan-x4plus",
    label: "x4plus (Photos & General)",
    detail: "General super-resolution upscaler (4x)",
  },
  {
    id: "realesr-animevideov3",
    label: "animevideov3 (Fast 2x / 3x / 4x)",
    detail: "Lightweight model supporting 2x, 3x, and 4x",
  },
];

const REALESRGAN_RELEASES_URL =
  "https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0";

async function createDemoLogoPngFile(): Promise<File> {
  const canvas = document.createElement("canvas");
  canvas.width = 240;
  canvas.height = 240;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    ctx.fillStyle = "#faf9f5";
    ctx.fillRect(0, 0, 240, 240);

    ctx.fillStyle = "#1c1917";
    ctx.beginPath();
    ctx.roundRect(24, 24, 192, 192, 28);
    ctx.fill();

    ctx.fillStyle = "#c2410c";
    ctx.beginPath();
    ctx.moveTo(120, 48);
    ctx.lineTo(192, 120);
    ctx.lineTo(120, 192);
    ctx.lineTo(48, 120);
    ctx.closePath();
    ctx.fill();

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
  const sseRef = useRef<EventSource | null>(null);
  const pollTimerRef = useRef<number | null>(null);

  const [caps, setCaps] = useState<ImageCapabilities | null>(null);
  const [file, setFile] = useState<File | null>(null);
  const [dropActive, setDropActive] = useState(false);

  // Step 1: Pure-Rust Preprocess Studio state
  const [preprocessResult, setPreprocessResult] =
    useState<PreprocessResponse | null>(null);
  const [preprocessSourceJobId, setPreprocessSourceJobId] = useState<
    string | null
  >(null);

  // Step 2: Optional Real-ESRGAN AI Upscale state
  const [upscaleModel, setUpscaleModel] = useState<UpscaleModel>(
    "realesrgan-x4plus-anime"
  );
  const [upscaleScale, setUpscaleScale] = useState<2 | 3 | 4>(4);
  const [upscaleBusy, setUpscaleBusy] = useState(false);
  const [upscaleJob, setUpscaleJob] = useState<JobRecord | null>(null);
  const [upscaleError, setUpscaleError] = useState<string | null>(null);

  // Step 3: Pure-Rust vtracer state
  const [preset, setPreset] = useState<VectorizePreset>("logo");
  const [colorPrecision, setColorPrecision] = useState<number>(6);
  const [filterSpeckle, setFilterSpeckle] = useState<number>(4);
  const [maxTraceDim, setMaxTraceDim] = useState<number>(1024);
  const [groupByColor, setGroupByColor] = useState<boolean>(true);

  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<VectorizeResponse | null>(null);
  const [tracedSourcePreviewUrl, setTracedSourcePreviewUrl] = useState<
    string | null
  >(null);
  const [tracedSourceLabel, setTracedSourceLabel] = useState<string>(
    "Original Raster"
  );
  const [error, setError] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // Step 3: Opt-in AI SVG Refine state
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
      closeSse();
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

  function closeSse() {
    if (sseRef.current) {
      sseRef.current.close();
      sseRef.current = null;
    }
    if (pollTimerRef.current !== null) {
      window.clearInterval(pollTimerRef.current);
      pollTimerRef.current = null;
    }
  }

  async function handleLoadDemo() {
    closeSse();
    const demo = await createDemoLogoPngFile();
    setFile(demo);
    setPreprocessResult(null);
    setPreprocessSourceJobId(null);
    setUpscaleJob(null);
    setUpscaleError(null);
    setResult(null);
    setTracedSourcePreviewUrl(null);
    setAiResult(null);
    setError(null);
    setAiError(null);
  }

  function handleClear() {
    closeSse();
    setFile(null);
    setPreprocessResult(null);
    setPreprocessSourceJobId(null);
    setUpscaleJob(null);
    setUpscaleError(null);
    setResult(null);
    setTracedSourcePreviewUrl(null);
    setAiResult(null);
    setError(null);
    setAiError(null);
    if (fileInputRef.current) fileInputRef.current.value = "";
  }

  function handleSelectUpscaleModel(nextModel: UpscaleModel) {
    setUpscaleModel(nextModel);
    if (nextModel !== "realesr-animevideov3") {
      setUpscaleScale(4);
    }
  }

  function applyJobSnapshot(nextJob: JobRecord) {
    setUpscaleJob(nextJob);
    if (
      nextJob.status === "completed" ||
      nextJob.status === "failed" ||
      nextJob.status === "cancelled"
    ) {
      closeSse();
      setUpscaleBusy(false);
      if (nextJob.status === "failed") {
        setUpscaleError(nextJob.error_message ?? "Real-ESRGAN job failed.");
      }
    }
  }

  async function handleRunUpscale(sourcePreprocessId?: string) {
    if (!sourcePreprocessId && !file) {
      setUpscaleError("Drop or select a PNG, JPEG, or WebP image first.");
      return;
    }
    closeSse();
    setUpscaleBusy(true);
    setUpscaleError(null);
    setUpscaleJob(null);
    try {
      const record = await enqueueImageUpscale(
        sourcePreprocessId ? null : file,
        {
          model: upscaleModel,
          scale: upscaleScale,
          sourcePreprocessId,
        }
      );
      setUpscaleJob(record);

      const es = new EventSource(`/api/jobs/${encodeURIComponent(record.id)}/events`);
      sseRef.current = es;
      es.addEventListener("progress", (evt: MessageEvent<string>) => {
        try {
          const nextJob = JSON.parse(evt.data) as JobRecord;
          if (!nextJob?.id) return;
          applyJobSnapshot(nextJob);
        } catch {
          // Ignore malformed SSE payload chunk
        }
      });
      es.onerror = () => {
        if (sseRef.current) {
          sseRef.current.close();
          sseRef.current = null;
        }
      };

      pollTimerRef.current = window.setInterval(() => {
        void fetchJobById(record.id)
          .then((fresh) => {
            applyJobSnapshot(fresh);
          })
          .catch(() => {
            // Keep silent during transient poll hiccups
          });
      }, 1500);
    } catch (err) {
      setUpscaleBusy(false);
      setUpscaleError(
        err instanceof Error ? err.message : "Failed starting AI Enhance job."
      );
    }
  }

  async function handleCancelUpscale() {
    if (!upscaleJob) return;
    try {
      await cancelJob(upscaleJob.id);
    } catch {
      // Ignore cancel race
    }
  }

  async function runVectorize(source?: {
    sourceJobId?: string;
    sourcePreprocessId?: string;
  }) {
    const sourceJobId = source?.sourceJobId;
    const sourcePreprocessId = source?.sourcePreprocessId;
    if (!sourceJobId && !sourcePreprocessId && !file) {
      setError("Drop or select a PNG, JPEG, or WebP image first.");
      return;
    }
    setBusy(true);
    setError(null);
    setAiResult(null);
    setAiError(null);
    try {
      const res = await vectorizeImage(
        sourceJobId || sourcePreprocessId ? null : file,
        {
          preset,
          colorPrecision,
          filterSpeckle,
          maxTraceDim,
          groupByColor,
          sourceJobId,
          sourcePreprocessId,
        }
      );
      setResult(res);
      if (sourcePreprocessId && preprocessResult?.id === sourcePreprocessId) {
        setTracedSourcePreviewUrl(preprocessResult.preview_url);
        setTracedSourceLabel("Preprocessed Clean PNG");
      } else if (sourceJobId && hdPreviewUrl) {
        setTracedSourcePreviewUrl(hdPreviewUrl);
        setTracedSourceLabel("AI Enhanced HD PNG");
      } else {
        setTracedSourcePreviewUrl(sourcePreviewUrl);
        setTracedSourceLabel("Original Raster");
      }
    } catch (err) {
      setResult(null);
      setError(err instanceof Error ? err.message : "Vectorization failed.");
    } finally {
      setBusy(false);
    }
  }

  async function handleVectorize(e: FormEvent) {
    e.preventDefault();
    if (preprocessResult) {
      await runVectorize({ sourcePreprocessId: preprocessResult.id });
    } else {
      await runVectorize();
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

  const hdPreviewUrl =
    upscaleJob && upscaleJob.status === "completed"
      ? `/api/jobs/${encodeURIComponent(upscaleJob.id)}/download?inline=true`
      : null;

  const expectedModelFile =
    upscaleModel === "realesr-animevideov3"
      ? `realesr-animevideov3-x${upscaleScale}`
      : upscaleModel;
  const isModelInstalled =
    !caps ||
    !caps.realesrgan_available ||
    caps.realesrgan_models.length === 0 ||
    caps.realesrgan_models.includes(expectedModelFile) ||
    caps.realesrgan_models.includes(upscaleModel);

  return (
    <div className="space-y-5">
      <section className="wb-panel p-4 sm:p-5 space-y-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <StatusTag tone="ok" label="PURE RUST PREPROCESS" />
          <StatusTag tone="ok" label="PURE RUST VTRACER" />
          <StatusTag
            tone={caps?.realesrgan_available ? "ok" : "neutral"}
            label={
              caps
                ? caps.realesrgan_available
                  ? "REAL-ESRGAN: READY"
                  : "REAL-ESRGAN: NOT INSTALLED"
                : "REAL-ESRGAN: ..."
            }
          />
          <StatusTag
            tone={caps && caps.ai_backend !== "none" ? "ok" : "neutral"}
            label={`AI REFINE: ${caps ? caps.ai_backend.toUpperCase() : "..."}`}
          />
        </div>
        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
          Crop regions, knock out dark backdrops, and quantize 3D cloth shading into flat solid colors in Rust before optional GPU AI upscale (Real-ESRGAN) and pure-Rust SVG tracing (vtracer).
        </p>
      </section>

      {/* Shared Image Dropzone */}
      <section className="wb-panel p-4 sm:p-5 space-y-4">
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
              setPreprocessResult(null);
              setPreprocessSourceJobId(null);
              setError(null);
              setUpscaleError(null);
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
              Source image (PNG / JPEG / WebP)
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
              setPreprocessResult(null);
              setPreprocessSourceJobId(null);
              setError(null);
              setUpscaleError(null);
            }}
            className="block w-full text-sm file:mr-3 file:min-h-[44px] file:rounded-[4px] file:border file:px-3 file:py-2 file:font-medium file:cursor-pointer"
          />

          {file && (
            <p
              className="font-mono text-xs tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              Selected: {file.name} ({(file.size / 1024).toFixed(1)} KB)
            </p>
          )}
        </div>

        <PreprocessStudio
          file={file}
          sourceImageUrl={
            preprocessSourceJobId && hdPreviewUrl
              ? hdPreviewUrl
              : sourcePreviewUrl
          }
          sourceJobId={preprocessSourceJobId}
          activeSourceLabel={
            preprocessSourceJobId
              ? "AI Enhanced HD Output"
              : file
                ? file.name
                : "No file loaded"
          }
          onResetSourceToOriginal={() => {
            setPreprocessSourceJobId(null);
            setPreprocessResult(null);
          }}
          result={preprocessResult}
          onResultChange={setPreprocessResult}
          onSendToUpscale={(preId) => void handleRunUpscale(preId)}
          onSendToVectorize={(preId) =>
            void runVectorize({ sourcePreprocessId: preId })
          }
          upscaleBusy={upscaleBusy}
          vectorizeBusy={busy}
          realesrganAvailable={Boolean(caps?.realesrgan_available)}
        />

        {/* Step 2: Optional Real-ESRGAN AI Enhance HD */}
        <div
          className="rounded-[4px] border p-3.5 space-y-3"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-xs font-semibold uppercase tracking-wider">
                Step 2 (Optional): Local AI Enhance / Upscale HD (Real-ESRGAN)
              </h2>
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Sharpen low-resolution logos or cropped regions locally on GPU before quantizing or tracing into SVG.
              </p>
            </div>
            {caps && caps.realesrgan_models.length > 0 && (
              <span
                className="font-mono text-[11px]"
                style={{ color: "var(--text-secondary)" }}
              >
                Models found: {caps.realesrgan_models.length}
              </span>
            )}
          </div>

          {caps && !caps.realesrgan_available && (
            <div
              className="flex flex-wrap items-center justify-between gap-2 rounded-[4px] border p-2.5 text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-default)",
              }}
            >
              <div className="space-y-0.5 min-w-0">
                <p className="font-medium">
                  Real-ESRGAN CLI is not installed yet (Vectorize below still works 100% offline).
                </p>
                <p
                  className="font-mono text-[11px] break-all"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {caps.realesrgan_install_hint}
                </p>
              </div>
              <button
                type="button"
                onClick={() => void copyText("esr_url", REALESRGAN_RELEASES_URL)}
                className="wb-btn-secondary shrink-0 text-xs font-mono min-h-[44px]"
              >
                {copiedId === "esr_url" ? "Copied URL" : "Copy Releases URL"}
              </button>
            </div>
          )}

          {caps &&
            caps.realesrgan_available &&
            caps.realesrgan_models.length === 0 && (
              <div
                role="alert"
                className="rounded-[4px] border p-2.5 text-xs space-y-1"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--status-warn, var(--border-default))",
                  color: "var(--status-err)",
                }}
              >
                <p className="font-medium">
                  Real-ESRGAN binary was found, but its models/ subfolder is empty or missing.
                </p>
                <p className="font-mono text-[11px]">
                  Note: v0.2.0 in Real-ESRGAN-ncnn-vulkan (2 MB) omits models/. Download realesrgan-ncnn-vulkan-20220424-windows.zip (43 MB) from github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0 which bundles models/.
                </p>
                <div className="pt-1">
                  <button
                    type="button"
                    onClick={() => void copyText("esr_url_models", REALESRGAN_RELEASES_URL)}
                    className="wb-btn-secondary text-xs font-mono min-h-[44px]"
                  >
                    {copiedId === "esr_url_models" ? "Copied v0.2.5.0 URL" : "Copy v0.2.5.0 Releases URL"}
                  </button>
                </div>
              </div>
            )}

          {!isModelInstalled && caps && (
              <div
                role="alert"
                className="rounded-[4px] border p-2.5 text-xs space-y-1"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-default)",
                  color: "var(--status-err)",
                }}
              >
                <p className="font-medium">
                  Model '{expectedModelFile}' was not found in your local models/ folder.
                </p>
                <p className="font-mono text-[11px]">
                  Detected models: {caps.realesrgan_models.join(", ")}
                </p>
              </div>
            )}

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <label className="block space-y-1 sm:col-span-2">
              <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Super-Resolution Model
              </span>
              <select
                value={upscaleModel}
                onChange={(e) =>
                  handleSelectUpscaleModel(e.target.value as UpscaleModel)
                }
                className="wb-input w-full font-mono text-xs min-h-[44px]"
              >
                {UPSCALE_MODELS.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.label}
                  </option>
                ))}
              </select>
            </label>

            <label className="block space-y-1">
              <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Scale Factor
              </span>
              <select
                value={upscaleScale}
                onChange={(e) =>
                  setUpscaleScale(Number(e.target.value) as 2 | 3 | 4)
                }
                disabled={upscaleModel !== "realesr-animevideov3"}
                className="wb-input w-full font-mono text-xs min-h-[44px]"
              >
                {upscaleModel === "realesr-animevideov3" && (
                  <>
                    <option value={2}>2x</option>
                    <option value={3}>3x</option>
                  </>
                )}
                <option value={4}>4x (Native)</option>
              </select>
            </label>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={upscaleBusy || !file}
              onClick={() => void handleRunUpscale()}
              className="wb-btn-secondary text-xs min-h-[44px]"
            >
              {upscaleBusy ? "Upscaling on GPU..." : "Run AI Enhance HD (Original)"}
            </button>
            {preprocessResult && (
              <button
                type="button"
                disabled={upscaleBusy}
                onClick={() => void handleRunUpscale(preprocessResult.id)}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                {upscaleBusy
                  ? "Upscaling Clean PNG..."
                  : "Run AI Enhance HD (Clean PNG)"}
              </button>
            )}
            {upscaleBusy && upscaleJob && (
              <button
                type="button"
                onClick={() => void handleCancelUpscale()}
                className="wb-btn-secondary text-xs min-h-[44px]"
                style={{ color: "var(--status-err)" }}
              >
                Cancel Job
              </button>
            )}
          </div>

          {upscaleJob && (
            <div
              className="rounded-[4px] border p-3 space-y-2.5"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-xs tabular-nums">
                <span>
                  Job {upscaleJob.status.toUpperCase()} ({upscaleJob.progress_pct}%)
                </span>
                <span style={{ color: "var(--text-secondary)" }}>
                  {upscaleJob.stage_message}
                </span>
              </div>
              <div
                className="h-2 w-full overflow-hidden rounded-[2px]"
                style={{ backgroundColor: "var(--bg-elevated)" }}
              >
                <div
                  className="h-full transition-[width]"
                  style={{
                    width: `${upscaleJob.progress_pct}%`,
                    backgroundColor: "var(--accent-primary)",
                  }}
                />
              </div>

              {hdPreviewUrl && (
                <div className="space-y-3 pt-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void runVectorize({ sourceJobId: upscaleJob.id })
                      }
                      className="wb-btn-primary text-xs min-h-[44px]"
                    >
                      {busy ? "Tracing HD..." : "Use HD Output for Vectorize -> SVG"}
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setPreprocessSourceJobId(upscaleJob.id);
                        setPreprocessResult(null);
                      }}
                      className="wb-btn-secondary text-xs min-h-[44px]"
                    >
                      Load HD into Preprocess Studio
                    </button>
                    <a
                      href={`/api/jobs/${encodeURIComponent(upscaleJob.id)}/download`}
                      download={upscaleJob.output_filename ?? "enhanced-hd.png"}
                      className="wb-btn-secondary inline-flex items-center justify-center text-xs min-h-[44px]"
                    >
                      Download HD PNG
                    </a>
                  </div>
                  <div
                    className="flex h-48 items-center justify-center overflow-hidden rounded-[4px] border p-2"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <img
                      src={hdPreviewUrl}
                      alt="AI Enhanced HD output"
                      className="max-h-full max-w-full object-contain"
                    />
                  </div>
                </div>
              )}
            </div>
          )}

          {upscaleError && (
            <p role="alert" className="text-xs font-mono" style={{ color: "var(--status-err)" }}>
              {upscaleError}
            </p>
          )}
        </div>
      </section>

      {/* Step 3: Pure-Rust vtracer Vectorize */}
      <form onSubmit={handleVectorize} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <h2 className="text-xs font-semibold uppercase tracking-wider">
          Step 3: Trace Image to Scalable SVG Code (Pure Rust vtracer)
        </h2>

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

        <label className="flex items-center gap-2 text-xs cursor-pointer min-h-[44px]">
          <input
            type="checkbox"
            checked={groupByColor}
            onChange={(e) => setGroupByColor(e.target.checked)}
            className="h-4 w-4"
          />
          <span>
            Group SVG paths by fill color (non-overlapping Cutout layers for CorelDRAW &amp; Figma)
          </span>
        </label>

        <div className="flex flex-wrap items-center justify-end gap-2">
          {preprocessResult && (
            <button
              type="button"
              disabled={busy || !file}
              onClick={() => void runVectorize()}
              className="wb-btn-secondary text-xs min-h-[44px]"
            >
              Trace Raw Original Instead
            </button>
          )}
          <button
            type="submit"
            disabled={busy}
            className="wb-btn-primary min-h-[44px]"
          >
            {busy
              ? "Tracing SVG..."
              : preprocessResult
                ? "Vectorize Clean PNG to SVG"
                : "Vectorize to SVG"}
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
                  paths
                  {result.grouped_by_color && result.color_groups > 0
                    ? ` | ${result.color_groups} color layers`
                    : ""}{" "}
                  | {(result.byte_size / 1024).toFixed(1)} KB |{" "}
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
                  {tracedSourceLabel} ({result.source_width}x{result.source_height})
                </span>
                {(tracedSourcePreviewUrl || hdPreviewUrl || sourcePreviewUrl) && (
                  <div className="flex h-56 items-center justify-center overflow-hidden rounded-[4px] border p-2" style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}>
                    <img
                      src={tracedSourcePreviewUrl ?? hdPreviewUrl ?? sourcePreviewUrl ?? ""}
                      alt="Traced input raster"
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

          {/* Step 4: Opt-in AI SVG Refinement */}
          <form onSubmit={handleRefineAi} className="wb-panel p-4 sm:p-5 space-y-4">
            <div>
              <h3 className="text-sm font-semibold uppercase tracking-wide">
                Step 4 (Optional): Refine or Edit SVG with AI Layer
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
