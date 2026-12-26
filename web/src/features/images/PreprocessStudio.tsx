import {
  useEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { preprocessImage } from "../../lib/api";
import type {
  CropRect,
  KnockoutMode,
  PreprocessResponse,
} from "../../lib/types";

interface PreprocessStudioProps {
  file: File | null;
  sourceImageUrl: string | null;
  sourceJobId: string | null;
  activeSourceLabel: string;
  onResetSourceToOriginal: () => void;
  result: PreprocessResponse | null;
  onResultChange: (next: PreprocessResponse | null) => void;
  onSendToUpscale: (preprocessId: string) => void;
  onSendToVectorize: (preprocessId: string) => void;
  upscaleBusy: boolean;
  vectorizeBusy: boolean;
  realesrganAvailable: boolean;
}

type StageTool = "crop" | "eyedropper";

interface Point {
  x: number;
  y: number;
}

const CHECKERBOARD_STYLE = {
  backgroundColor: "var(--bg-surface)",
  backgroundImage:
    "linear-gradient(45deg, rgba(128,128,128,0.18) 25%, transparent 25%), " +
    "linear-gradient(-45deg, rgba(128,128,128,0.18) 25%, transparent 25%), " +
    "linear-gradient(45deg, transparent 75%, rgba(128,128,128,0.18) 75%), " +
    "linear-gradient(-45deg, transparent 75%, rgba(128,128,128,0.18) 75%)",
  backgroundSize: "16px 16px",
  backgroundPosition: "0 0, 0 8px, 8px -8px, -8px 0px",
};

function rgbToHex(r: number, g: number, b: number): string {
  const toHex = (n: number) => Math.max(0, Math.min(255, n)).toString(16).padStart(2, "0");
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

export function PreprocessStudio({
  file,
  sourceImageUrl,
  sourceJobId,
  activeSourceLabel,
  onResetSourceToOriginal,
  result,
  onResultChange,
  onSendToUpscale,
  onSendToVectorize,
  upscaleBusy,
  vectorizeBusy,
  realesrganAvailable,
}: PreprocessStudioProps) {
  const imgRef = useRef<HTMLImageElement | null>(null);
  const samplerCanvasRef = useRef<HTMLCanvasElement | null>(null);

  const [naturalSize, setNaturalSize] = useState<{ w: number; h: number } | null>(null);
  const [stageTool, setStageTool] = useState<StageTool>("crop");
  const [crop, setCrop] = useState<CropRect | null>(null);
  const [dragStart, setDragStart] = useState<Point | null>(null);

  const [knockoutMode, setKnockoutMode] = useState<KnockoutMode>("auto_corners");
  const [knockoutColor, setKnockoutColor] = useState<string>("#121212");
  const [softAutoBase, setSoftAutoBase] = useState<boolean>(false);
  const [lockFadeInk, setLockFadeInk] = useState<boolean>(true);
  const [fadeInkColor, setFadeInkColor] = useState<string>("#121212");
  const [eyedropperTarget, setEyedropperTarget] = useState<"base" | "ink">("base");
  const [knockoutTolerance, setKnockoutTolerance] = useState<number>(18);
  const [knockoutEdgeOnly, setKnockoutEdgeOnly] = useState<boolean>(true);
  const [smoothRadius, setSmoothRadius] = useState<number>(1);
  const [quantizeEnabled, setQuantizeEnabled] = useState<boolean>(true);
  const [quantizeColors, setQuantizeColors] = useState<number>(6);

  const [busy, setBusy] = useState<boolean>(false);
  const [mergeBusy, setMergeBusy] = useState<boolean>(false);
  const [mergeMode, setMergeMode] = useState<boolean>(false);
  const [mergeSources, setMergeSources] = useState<string[]>([]);
  const [mergeTarget, setMergeTarget] = useState<string>("");
  const [error, setError] = useState<string | null>(null);
  const [copiedHex, setCopiedHex] = useState<string | null>(null);

  useEffect(() => {
    setCrop(null);
    setNaturalSize(null);
    setMergeMode(false);
    setMergeSources([]);
    setMergeTarget("");
    setError(null);
  }, [sourceImageUrl]);

  function clientToImageCoords(clientX: number, clientY: number): Point | null {
    const imgEl = imgRef.current;
    if (!imgEl || !naturalSize) return null;
    const rect = imgEl.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    const nx = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    const ny = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));
    return {
      x: Math.round(nx * naturalSize.w),
      y: Math.round(ny * naturalSize.h),
    };
  }

  function samplePixelHex(pt: Point): string | null {
    const imgEl = imgRef.current;
    if (!imgEl || !naturalSize) return null;
    let canvas = samplerCanvasRef.current;
    if (!canvas) {
      canvas = document.createElement("canvas");
      samplerCanvasRef.current = canvas;
    }
    if (canvas.width !== naturalSize.w || canvas.height !== naturalSize.h) {
      canvas.width = naturalSize.w;
      canvas.height = naturalSize.h;
    }
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return null;
    try {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(imgEl, 0, 0, naturalSize.w, naturalSize.h);
      const sx = Math.max(0, Math.min(naturalSize.w - 1, pt.x));
      const sy = Math.max(0, Math.min(naturalSize.h - 1, pt.y));
      const data = ctx.getImageData(sx, sy, 1, 1).data;
      return rgbToHex(data[0], data[1], data[2]);
    } catch {
      return null;
    }
  }

  function handlePointerDown(e: ReactPointerEvent<HTMLDivElement>) {
    const pt = clientToImageCoords(e.clientX, e.clientY);
    if (!pt) return;

    if (stageTool === "eyedropper") {
      const hex = samplePixelHex(pt);
      if (hex) {
        if (knockoutMode === "soft_alpha" && eyedropperTarget === "ink") {
          setLockFadeInk(true);
          setFadeInkColor(hex);
        } else {
          if (knockoutMode !== "soft_alpha") {
            setKnockoutMode("pick_color");
          } else {
            setSoftAutoBase(false);
          }
          setKnockoutColor(hex);
        }
      }
      return;
    }

    e.currentTarget.setPointerCapture(e.pointerId);
    setDragStart(pt);
    setCrop({ x: pt.x, y: pt.y, width: 1, height: 1 });
  }

  function handlePointerMove(e: ReactPointerEvent<HTMLDivElement>) {
    if (!dragStart || stageTool !== "crop") return;
    const pt = clientToImageCoords(e.clientX, e.clientY);
    if (!pt) return;

    const x = Math.min(dragStart.x, pt.x);
    const y = Math.min(dragStart.y, pt.y);
    const width = Math.max(1, Math.abs(pt.x - dragStart.x));
    const height = Math.max(1, Math.abs(pt.y - dragStart.y));
    setCrop({ x, y, width, height });
  }

  function handlePointerUp(e: ReactPointerEvent<HTMLDivElement>) {
    if (!dragStart) return;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    setDragStart(null);
    if (crop && (crop.width < 8 || crop.height < 8)) {
      setCrop(null);
    }
  }

  function applyQuickRegion(kind: "full" | "left" | "right" | "center") {
    if (!naturalSize) return;
    const { w, h } = naturalSize;
    if (kind === "full") {
      setCrop(null);
      return;
    }
    if (kind === "left") {
      setCrop({ x: 0, y: 0, width: Math.max(1, Math.floor(w / 2)), height: h });
      return;
    }
    if (kind === "right") {
      const half = Math.floor(w / 2);
      setCrop({ x: half, y: 0, width: Math.max(1, w - half), height: h });
      return;
    }
    const cw = Math.max(1, Math.round(w * 0.6));
    const ch = Math.max(1, Math.round(h * 0.6));
    setCrop({
      x: Math.floor((w - cw) / 2),
      y: Math.floor((h - ch) / 2),
      width: cw,
      height: ch,
    });
  }

  function updateNumericCrop(field: keyof CropRect, rawVal: string) {
    if (!naturalSize) return;
    const num = Number.parseInt(rawVal, 10);
    if (!Number.isFinite(num)) return;
    const base: CropRect = crop ?? {
      x: 0,
      y: 0,
      width: naturalSize.w,
      height: naturalSize.h,
    };
    const next = { ...base, [field]: Math.max(0, num) };
    next.x = Math.min(next.x, Math.max(0, naturalSize.w - 1));
    next.y = Math.min(next.y, Math.max(0, naturalSize.h - 1));
    next.width = Math.max(1, Math.min(next.width, naturalSize.w - next.x));
    next.height = Math.max(1, Math.min(next.height, naturalSize.h - next.y));
    setCrop(next);
  }

  async function handleRunPreprocess() {
    if (!file && !sourceJobId) {
      setError("Select or drop a PNG, JPEG, or WebP image above first.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await preprocessImage(sourceJobId ? null : file, {
        sourceJobId: sourceJobId ?? undefined,
        crop,
        knockoutMode,
        knockoutColor:
          knockoutMode === "pick_color" ||
          (knockoutMode === "soft_alpha" && !softAutoBase)
            ? knockoutColor
            : undefined,
        fadeInkColor:
          knockoutMode === "soft_alpha" && lockFadeInk
            ? fadeInkColor
            : undefined,
        knockoutTolerance,
        knockoutEdgeOnly,
        smoothRadius,
        quantizeColors:
          knockoutMode === "soft_alpha"
            ? null
            : quantizeEnabled
              ? quantizeColors
              : null,
      });
      onResultChange(res);
      setMergeSources([]);
      setMergeTarget(res.palette[0]?.hex ?? "");
    } catch (err) {
      onResultChange(null);
      setError(err instanceof Error ? err.message : "Preprocessing failed.");
    } finally {
      setBusy(false);
    }
  }

  function toggleMergeSource(hex: string) {
    setMergeSources((prev) =>
      prev.includes(hex) ? prev.filter((item) => item !== hex) : [...prev, hex]
    );
  }

  async function handleMergePaletteColors() {
    if (!result) return;
    const target = mergeTarget.trim().toLowerCase();
    const sources = mergeSources.filter((s) => s.toLowerCase() !== target);
    if (!/^#[0-9a-f]{6}$/.test(target)) {
      setError("Select or enter a valid #RRGGBB target color to merge into.");
      return;
    }
    if (sources.length === 0) {
      setError("Select at least one shadow/extra swatch to merge into the target color.");
      return;
    }
    const paletteRemap: Record<string, string> = {};
    for (const src of sources) {
      paletteRemap[src] = target;
    }
    setMergeBusy(true);
    setError(null);
    try {
      const next = await preprocessImage(null, {
        sourcePreprocessId: result.id,
        knockoutMode: "none",
        knockoutTolerance: 0,
        knockoutEdgeOnly: true,
        smoothRadius: 0,
        quantizeColors: null,
        paletteRemap,
      });
      onResultChange(next);
      setMergeSources([]);
      setMergeTarget(next.palette[0]?.hex ?? target);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Palette merge failed.");
    } finally {
      setMergeBusy(false);
    }
  }

  async function copyHex(hex: string) {
    try {
      await navigator.clipboard.writeText(hex);
      setCopiedHex(hex);
      window.setTimeout(() => setCopiedHex(null), 1500);
    } catch {
      // Ignore clipboard permission errors in headless runs
    }
  }

  const cropOverlayStyle =
    crop && naturalSize
      ? {
          left: `${(crop.x / naturalSize.w) * 100}%`,
          top: `${(crop.y / naturalSize.h) * 100}%`,
          width: `${(crop.width / naturalSize.w) * 100}%`,
          height: `${(crop.height / naturalSize.h) * 100}%`,
        }
      : null;

  return (
    <div
      className="rounded-[4px] border p-3.5 space-y-4"
      style={{
        backgroundColor: "var(--bg-elevated)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="space-y-0.5 min-w-0">
          <h2 className="text-xs font-semibold uppercase tracking-wider">
            Step 1 (Optional): Preprocess Studio (Crop, Knock-out &amp; Color Quantize)
          </h2>
          <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
            Isolate a logo or jersey panel, knock out the backdrop, and flatten 3D cloth shading into solid colors before upscaling or SVG tracing.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <span
            className="font-mono text-[11px] rounded-[2px] border px-2 py-1"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-secondary)",
            }}
          >
            Source: {activeSourceLabel}
          </span>
          {sourceJobId && (
            <button
              type="button"
              onClick={onResetSourceToOriginal}
              className="wb-btn-secondary text-xs min-h-[44px]"
            >
              Switch Back to Original Upload
            </button>
          )}
        </div>
      </div>

      {!sourceImageUrl ? (
        <div
          className="rounded-[4px] border border-dashed p-4 text-xs"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-default)",
            color: "var(--text-secondary)",
          }}
        >
          No image loaded yet. Drop an image or click &quot;Load Demo Logo PNG&quot; above to activate interactive region cropping, color sampling, and quantization.
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
          {/* Interactive Crop & Eyedropper Stage */}
          <div className="space-y-3 lg:col-span-7 min-w-0">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2" role="group" aria-label="Canvas tool mode">
                <button
                  type="button"
                  aria-pressed={stageTool === "crop"}
                  onClick={() => setStageTool("crop")}
                  className="min-h-[44px] rounded-[4px] border px-3 text-xs font-medium cursor-pointer"
                  style={
                    stageTool === "crop"
                      ? {
                          backgroundColor: "var(--accent-primary)",
                          borderColor: "var(--accent-primary)",
                          color: "var(--accent-ink)",
                        }
                      : {
                          backgroundColor: "var(--bg-surface)",
                          borderColor: "var(--border-default)",
                          color: "var(--text-primary)",
                        }
                  }
                >
                  Drag Crop Box
                </button>
                <button
                  type="button"
                  aria-pressed={stageTool === "eyedropper"}
                  onClick={() => setStageTool("eyedropper")}
                  className="min-h-[44px] rounded-[4px] border px-3 text-xs font-medium cursor-pointer"
                  style={
                    stageTool === "eyedropper"
                      ? {
                          backgroundColor: "var(--accent-primary)",
                          borderColor: "var(--accent-primary)",
                          color: "var(--accent-ink)",
                        }
                      : {
                          backgroundColor: "var(--bg-surface)",
                          borderColor: "var(--border-default)",
                          color: "var(--text-primary)",
                        }
                  }
                >
                  Pick Backdrop Color
                </button>
              </div>
              {naturalSize && (
                <span
                  className="font-mono text-[11px] tabular-nums"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {naturalSize.w}x{naturalSize.h}px
                  {crop ? ` | Crop: ${crop.width}x${crop.height}px` : " | Full"}
                </span>
              )}
            </div>

            <div
              className="flex items-center justify-center rounded-[4px] border p-2 overflow-hidden select-none"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-default)",
              }}
            >
              <div
                onPointerDown={handlePointerDown}
                onPointerMove={handlePointerMove}
                onPointerUp={handlePointerUp}
                className="relative inline-block max-w-full touch-none"
                style={{
                  cursor: stageTool === "eyedropper" ? "crosshair" : "crosshair",
                }}
              >
                <img
                  ref={imgRef}
                  src={sourceImageUrl}
                  alt="Interactive preprocessing canvas"
                  draggable={false}
                  onLoad={(e) => {
                    const target = e.currentTarget;
                    if (target.naturalWidth > 0 && target.naturalHeight > 0) {
                      setNaturalSize({
                        w: target.naturalWidth,
                        h: target.naturalHeight,
                      });
                    }
                  }}
                  className="block max-h-[340px] max-w-full w-auto h-auto object-contain"
                />

                {cropOverlayStyle && (
                  <div
                    aria-hidden="true"
                    className="pointer-events-none absolute border-2"
                    style={{
                      ...cropOverlayStyle,
                      borderColor: "var(--accent-primary)",
                      boxShadow: "0 0 0 9999px rgba(0, 0, 0, 0.45)",
                    }}
                  />
                )}
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => applyQuickRegion("full")}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Full Image
              </button>
              <button
                type="button"
                onClick={() => applyQuickRegion("left")}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Left Half (Front)
              </button>
              <button
                type="button"
                onClick={() => applyQuickRegion("right")}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Right Half (Back)
              </button>
              <button
                type="button"
                onClick={() => applyQuickRegion("center")}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Center 60%
              </button>
            </div>

            {naturalSize && (
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                <label className="block space-y-1">
                  <span className="font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                    Crop X
                  </span>
                  <input
                    type="number"
                    min={0}
                    max={naturalSize.w - 1}
                    value={crop ? crop.x : 0}
                    onChange={(e) => updateNumericCrop("x", e.target.value)}
                    className="wb-input w-full font-mono text-xs tabular-nums min-h-[44px]"
                  />
                </label>
                <label className="block space-y-1">
                  <span className="font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                    Crop Y
                  </span>
                  <input
                    type="number"
                    min={0}
                    max={naturalSize.h - 1}
                    value={crop ? crop.y : 0}
                    onChange={(e) => updateNumericCrop("y", e.target.value)}
                    className="wb-input w-full font-mono text-xs tabular-nums min-h-[44px]"
                  />
                </label>
                <label className="block space-y-1">
                  <span className="font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                    Width
                  </span>
                  <input
                    type="number"
                    min={1}
                    max={naturalSize.w}
                    value={crop ? crop.width : naturalSize.w}
                    onChange={(e) => updateNumericCrop("width", e.target.value)}
                    className="wb-input w-full font-mono text-xs tabular-nums min-h-[44px]"
                  />
                </label>
                <label className="block space-y-1">
                  <span className="font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                    Height
                  </span>
                  <input
                    type="number"
                    min={1}
                    max={naturalSize.h}
                    value={crop ? crop.height : naturalSize.h}
                    onChange={(e) => updateNumericCrop("height", e.target.value)}
                    className="wb-input w-full font-mono text-xs tabular-nums min-h-[44px]"
                  />
                </label>
              </div>
            )}
          </div>

          {/* Controls Column */}
          <div className="space-y-3.5 lg:col-span-5 min-w-0">
            <div
              className="rounded-[4px] border p-3 space-y-3"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <span className="block text-xs font-semibold">
                Backdrop Knock-out &amp; Fade Alpha
              </span>
              <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-4" role="group" aria-label="Backdrop knock-out mode">
                {(
                  [
                    { id: "none", label: "Off" },
                    { id: "auto_corners", label: "Auto Corners" },
                    { id: "pick_color", label: "Pick Color" },
                    { id: "soft_alpha", label: "Soft Fade Alpha" },
                  ] as const
                ).map((opt) => {
                  const active = knockoutMode === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      aria-pressed={active}
                      onClick={() => {
                        setKnockoutMode(opt.id);
                        if (opt.id === "soft_alpha" && knockoutTolerance > 25) {
                          setKnockoutTolerance(12);
                        }
                      }}
                      className="min-h-[44px] rounded-[4px] border px-2 text-xs font-medium cursor-pointer"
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
                      {opt.label}
                    </button>
                  );
                })}
              </div>

              {(knockoutMode === "pick_color" || knockoutMode === "soft_alpha") && (
                <div className="space-y-2.5">
                  {knockoutMode === "soft_alpha" && (
                    <label className="flex items-center gap-2 text-xs cursor-pointer min-h-[44px]">
                      <input
                        type="checkbox"
                        checked={softAutoBase}
                        onChange={(e) => setSoftAutoBase(e.target.checked)}
                        className="h-4 w-4"
                      />
                      <span>Auto-detect base color to unmix from corners</span>
                    </label>
                  )}

                  {(knockoutMode === "pick_color" || !softAutoBase) && (
                    <div className="space-y-1">
                      <span className="font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                        {knockoutMode === "soft_alpha"
                          ? "Base Fabric Color to Turn Transparent"
                          : "Backdrop Color to Remove"}
                      </span>
                      <div className="flex flex-wrap items-center gap-2">
                        <input
                          type="color"
                          aria-label="Knock-out color picker"
                          value={/^#[0-9a-fA-F]{6}$/.test(knockoutColor) ? knockoutColor : "#121212"}
                          onChange={(e) => setKnockoutColor(e.target.value)}
                          className="h-[44px] w-12 cursor-pointer rounded-[4px] border p-1"
                          style={{
                            backgroundColor: "var(--bg-elevated)",
                            borderColor: "var(--border-default)",
                          }}
                        />
                        <input
                          type="text"
                          aria-label="Knock-out hex color"
                          value={knockoutColor}
                          onChange={(e) => setKnockoutColor(e.target.value)}
                          placeholder="#c81e1e"
                          className="wb-input flex-1 min-w-[110px] font-mono text-xs min-h-[44px]"
                        />
                        {knockoutMode === "soft_alpha" && (
                          <button
                            type="button"
                            onClick={() => {
                              setEyedropperTarget("base");
                              setStageTool("eyedropper");
                            }}
                            className="wb-btn-secondary text-xs min-h-[44px]"
                          >
                            Pick Base
                          </button>
                        )}
                      </div>
                    </div>
                  )}

                  {knockoutMode === "soft_alpha" && (
                    <div className="space-y-2 pt-1 border-t" style={{ borderColor: "var(--border-subtle)" }}>
                      <label className="flex items-center gap-2 text-xs cursor-pointer min-h-[44px]">
                        <input
                          type="checkbox"
                          checked={lockFadeInk}
                          onChange={(e) => setLockFadeInk(e.target.checked)}
                          className="h-4 w-4"
                        />
                        <span>Lock single fade ink color (clean halo-free smoke/gradient)</span>
                      </label>
                      {lockFadeInk && (
                        <div className="flex flex-wrap items-center gap-2">
                          <input
                            type="color"
                            aria-label="Fade ink color picker"
                            value={/^#[0-9a-fA-F]{6}$/.test(fadeInkColor) ? fadeInkColor : "#121212"}
                            onChange={(e) => setFadeInkColor(e.target.value)}
                            className="h-[44px] w-12 cursor-pointer rounded-[4px] border p-1"
                            style={{
                              backgroundColor: "var(--bg-elevated)",
                              borderColor: "var(--border-default)",
                            }}
                          />
                          <input
                            type="text"
                            aria-label="Fade ink hex color"
                            value={fadeInkColor}
                            onChange={(e) => setFadeInkColor(e.target.value)}
                            placeholder="#121212"
                            className="wb-input flex-1 min-w-[110px] font-mono text-xs min-h-[44px]"
                          />
                          <button
                            type="button"
                            onClick={() => {
                              setEyedropperTarget("ink");
                              setStageTool("eyedropper");
                            }}
                            className="wb-btn-secondary text-xs min-h-[44px]"
                          >
                            Pick Ink
                          </button>
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}

              {knockoutMode !== "none" && (
                <>
                  <label className="block space-y-1">
                    <span className="flex items-center justify-between text-xs font-mono tabular-nums">
                      <span style={{ color: "var(--text-secondary)" }}>
                        {knockoutMode === "soft_alpha"
                          ? "Noise Deadzone (Fade Floor)"
                          : "Color Tolerance"}
                      </span>
                      <span>{knockoutTolerance}%</span>
                    </span>
                    <input
                      type="range"
                      min={0}
                      max={100}
                      value={knockoutTolerance}
                      onChange={(e) => setKnockoutTolerance(Number(e.target.value))}
                      className="w-full min-h-[36px]"
                    />
                  </label>
                  {knockoutMode !== "soft_alpha" && (
                    <label className="flex items-center gap-2 text-xs cursor-pointer min-h-[44px]">
                      <input
                        type="checkbox"
                        checked={knockoutEdgeOnly}
                        onChange={(e) => setKnockoutEdgeOnly(e.target.checked)}
                        className="h-4 w-4"
                      />
                      <span>Edge flood-fill only (preserve dark shapes inside artwork)</span>
                    </label>
                  )}
                </>
              )}
            </div>

            <div
              className="rounded-[4px] border p-3 space-y-3"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <span className="block text-xs font-semibold">
                Flatten Shading &amp; Quantize Palette
              </span>

              <label className="block space-y-1">
                <span className="flex items-center justify-between text-xs font-mono tabular-nums">
                  <span style={{ color: "var(--text-secondary)" }}>Edge-Preserving Smooth</span>
                  <span>
                    {smoothRadius === 0
                      ? "Off"
                      : smoothRadius === 1
                        ? "Light (3x3)"
                        : smoothRadius === 2
                          ? "Medium (5x5)"
                          : "Strong (7x7)"}
                  </span>
                </span>
                <input
                  type="range"
                  min={0}
                  max={3}
                  value={smoothRadius}
                  onChange={(e) => setSmoothRadius(Number(e.target.value))}
                  className="w-full min-h-[36px]"
                />
              </label>

              {knockoutMode === "soft_alpha" ? (
                <p
                  className="rounded-[4px] border p-2 text-xs"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-secondary)",
                  }}
                >
                  Soft Fade Alpha preserves smooth 0..255 transparency for smoky gradients and sublimation overlays. K-Means hard quantization is automatically bypassed so fades stay silky instead of banding.
                </p>
              ) : (
                <>
                  <label className="flex items-center gap-2 text-xs cursor-pointer min-h-[44px]">
                    <input
                      type="checkbox"
                      checked={quantizeEnabled}
                      onChange={(e) => setQuantizeEnabled(e.target.checked)}
                      className="h-4 w-4"
                    />
                    <span>Quantize into solid color layers (K-Means)</span>
                  </label>

                  {quantizeEnabled && (
                    <label className="block space-y-1">
                      <span className="flex items-center justify-between text-xs font-mono tabular-nums">
                        <span style={{ color: "var(--text-secondary)" }}>Target Solid Colors</span>
                        <span>{quantizeColors} colors</span>
                      </span>
                      <input
                        type="range"
                        min={2}
                        max={16}
                        value={quantizeColors}
                        onChange={(e) => setQuantizeColors(Number(e.target.value))}
                        className="w-full min-h-[36px]"
                      />
                    </label>
                  )}
                </>
              )}
            </div>

            <button
              type="button"
              disabled={busy || (!file && !sourceJobId)}
              onClick={() => void handleRunPreprocess()}
              className="wb-btn-primary w-full text-xs min-h-[44px]"
            >
              {busy ? "Preprocessing Image in Rust..." : "Apply Preprocess Preview"}
            </button>

            {error && (
              <p role="alert" className="text-xs font-mono" style={{ color: "var(--status-err)" }}>
                {error}
              </p>
            )}
          </div>
        </div>
      )}

      {result && (
        <div
          className="rounded-[4px] border p-3.5 space-y-3"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-default)",
          }}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="font-mono text-xs tabular-nums space-y-0.5">
              <div className="font-semibold">
                Clean PNG Ready: {result.output_width}x{result.output_height}px ({(result.byte_size / 1024).toFixed(1)} KB, {result.duration_ms} ms)
              </div>
              <div style={{ color: "var(--text-secondary)" }}>
                Source: {result.source_width}x{result.source_height}px
                {result.detected_bg_hex
                  ? result.knockout_mode === "soft_alpha"
                    ? ` | Unmixed ${result.detected_bg_hex}${result.fade_ink_hex ? ` -> ${result.fade_ink_hex}` : ""} (${result.soft_alpha_pixels.toLocaleString()} fade px, ${result.removed_bg_pixels.toLocaleString()} clear px)`
                    : ` | Knocked out ${result.removed_bg_pixels.toLocaleString()} px around ${result.detected_bg_hex}`
                  : ""}
                {result.remapped_pixels > 0
                  ? ` | Merged ${result.remapped_pixels.toLocaleString()} px`
                  : ""}
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                disabled={vectorizeBusy}
                onClick={() => onSendToVectorize(result.id)}
                className="wb-btn-primary text-xs min-h-[44px]"
              >
                {vectorizeBusy ? "Tracing Clean PNG..." : "Trace Clean PNG -> SVG"}
              </button>
              {realesrganAvailable && (
                <button
                  type="button"
                  disabled={upscaleBusy}
                  onClick={() => onSendToUpscale(result.id)}
                  className="wb-btn-secondary text-xs min-h-[44px]"
                >
                  {upscaleBusy ? "Upscaling..." : "Send to AI Upscale HD"}
                </button>
              )}
              <a
                href={result.download_url}
                download={result.download_filename}
                className="wb-btn-secondary inline-flex items-center justify-center text-xs min-h-[44px]"
              >
                Download Clean PNG
              </a>
            </div>
          </div>

          <div
            className="flex h-60 items-center justify-center overflow-hidden rounded-[4px] border p-2"
            style={{
              ...CHECKERBOARD_STYLE,
              borderColor: "var(--border-subtle)",
            }}
          >
            <img
              src={result.preview_url}
              alt="Preprocessed clean image preview"
              className="max-h-full max-w-full object-contain"
            />
          </div>

          {result.palette.length > 0 && (
            <div className="space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span
                  className="font-mono text-[11px]"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {mergeMode
                    ? "Select shadow/extra swatches to merge into the target color:"
                    : "Extracted Dominant Palette (click any swatch to copy HEX):"}
                </span>
                {result.palette.length >= 2 && (
                  <button
                    type="button"
                    aria-pressed={mergeMode}
                    onClick={() => {
                      const nextMode = !mergeMode;
                      setMergeMode(nextMode);
                      setMergeSources([]);
                      if (nextMode && !mergeTarget && result.palette[0]) {
                        setMergeTarget(result.palette[0].hex);
                      }
                    }}
                    className="min-h-[44px] rounded-[4px] border px-3 text-xs font-medium cursor-pointer"
                    style={
                      mergeMode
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
                    {mergeMode ? "Done Merging Palette" : "Merge Shadow Colors"}
                  </button>
                )}
              </div>

              <div className="flex flex-wrap gap-2">
                {result.palette.map((swatch) => {
                  const selectedSource = mergeMode && mergeSources.includes(swatch.hex);
                  const isTarget = mergeMode && mergeTarget.toLowerCase() === swatch.hex.toLowerCase();
                  return (
                    <button
                      key={swatch.hex}
                      type="button"
                      aria-pressed={mergeMode ? selectedSource : undefined}
                      onClick={() => {
                        if (mergeMode) {
                          toggleMergeSource(swatch.hex);
                        } else {
                          void copyHex(swatch.hex);
                        }
                      }}
                      className="inline-flex min-h-[44px] items-center gap-2 rounded-[4px] border px-2.5 py-1.5 font-mono text-xs tabular-nums cursor-pointer"
                      style={
                        selectedSource
                          ? {
                              backgroundColor: "var(--accent-primary)",
                              borderColor: "var(--accent-primary)",
                              color: "var(--accent-ink)",
                            }
                          : {
                              backgroundColor: "var(--bg-elevated)",
                              borderColor: isTarget ? "var(--accent-primary)" : "var(--border-default)",
                              color: "var(--text-primary)",
                            }
                      }
                    >
                      <span
                        aria-hidden="true"
                        className="h-4 w-4 rounded-[2px] border shrink-0"
                        style={{
                          backgroundColor: swatch.hex,
                          borderColor: "var(--border-default)",
                        }}
                      />
                      <span>
                        {!mergeMode && copiedHex === swatch.hex
                          ? "Copied"
                          : `${swatch.hex.toUpperCase()} (${swatch.percent.toFixed(1)}%)${selectedSource ? " [MERGE]" : isTarget ? " [TARGET]" : ""}`}
                      </span>
                    </button>
                  );
                })}
              </div>

              {mergeMode && (
                <div
                  className="flex flex-wrap items-end gap-2 rounded-[4px] border p-2.5"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <label className="block space-y-1 flex-1 min-w-[160px]">
                    <span className="font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                      Merge Into Target Color
                    </span>
                    <select
                      value={
                        result.palette.some((s) => s.hex.toLowerCase() === mergeTarget.toLowerCase())
                          ? result.palette.find((s) => s.hex.toLowerCase() === mergeTarget.toLowerCase())?.hex
                          : "__custom__"
                      }
                      onChange={(e) => {
                        if (e.target.value !== "__custom__") {
                          setMergeTarget(e.target.value);
                        }
                      }}
                      className="wb-input w-full font-mono text-xs min-h-[44px]"
                    >
                      {result.palette.map((s) => (
                        <option key={s.hex} value={s.hex}>
                          {s.hex.toUpperCase()} ({s.percent.toFixed(1)}%)
                        </option>
                      ))}
                      <option value="__custom__">Custom HEX...</option>
                    </select>
                  </label>
                  <label className="block space-y-1 w-[124px]">
                    <span className="font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                      Target HEX
                    </span>
                    <input
                      type="text"
                      value={mergeTarget}
                      onChange={(e) => setMergeTarget(e.target.value)}
                      placeholder="#c81e1e"
                      className="wb-input w-full font-mono text-xs min-h-[44px]"
                    />
                  </label>
                  <button
                    type="button"
                    disabled={mergeBusy || mergeSources.length === 0}
                    onClick={() => void handleMergePaletteColors()}
                    className="wb-btn-primary text-xs min-h-[44px]"
                  >
                    {mergeBusy
                      ? "Merging..."
                      : `Merge ${mergeSources.length} Color${mergeSources.length === 1 ? "" : "s"}`}
                  </button>
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
