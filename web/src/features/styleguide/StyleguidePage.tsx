import { useState } from "react";
import {
  BlueprintFrame,
  BracketTag,
  Button,
  Checkbox,
  Field,
  Input,
  Modal,
  RulerDivider,
  SegmentedScaleBar,
  Select,
  SpecStamp,
  StatePlate,
  Tabs,
  TitleBlockTable,
  type StatePlateVariant,
} from "../../components/ui";
import type { Theme } from "../../hooks/useTheme";

interface StyleguidePageProps {
  theme: Theme;
  onToggleTheme: () => void;
  onBackToDashboard: () => void;
}

interface SwatchSpec {
  token: string;
  lightHex: string;
  darkHex: string;
  role: string;
  sampleInk?: "primary" | "on-accent";
}

// audit-ignore: static documentation labels mirroring design-tokens.css values
const SURFACE_SWATCHES: SwatchSpec[] = [
  {
    token: "--surface-canvas",
    lightHex: "#F4F7FC", // audit-ignore
    darkHex: "#081229", // audit-ignore
    role: "Outer blueprint drafting sheet",
    sampleInk: "primary",
  },
  {
    token: "--surface-card",
    lightHex: "#FFFFFF", // audit-ignore
    darkHex: "#0D1B3B", // audit-ignore
    role: "Primary specification plate & panel",
    sampleInk: "primary",
  },
  {
    token: "--surface-elevated",
    lightHex: "#F8FAFF", // audit-ignore
    darkHex: "#132652", // audit-ignore
    role: "Inputs, header strips, nested wells",
    sampleInk: "primary",
  },
  {
    token: "--surface-muted",
    lightHex: "#E8EFFB", // audit-ignore
    darkHex: "#102046", // audit-ignore
    role: "Table headers, code wells, tracks",
    sampleInk: "primary",
  },
  {
    token: "--accent-primary",
    lightHex: "#0B43DC", // audit-ignore
    darkHex: "#4F8BFF", // audit-ignore
    role: "Primary CTA, active navigation fill",
    sampleInk: "on-accent",
  },
  {
    token: "--accent-primary-hover",
    lightHex: "#0832AD", // audit-ignore
    darkHex: "#74A4FF", // audit-ignore
    role: "Hover / pressed cobalt CTA state",
    sampleInk: "on-accent",
  },
];

// audit-ignore: static documentation labels mirroring design-tokens.css values
const INK_BORDER_SWATCHES: SwatchSpec[] = [
  {
    token: "--ink-primary",
    lightHex: "#0F2159", // audit-ignore
    darkHex: "#EEF4FF", // audit-ignore
    role: "Primary headings & body copy",
  },
  {
    token: "--ink-secondary",
    lightHex: "#334A85", // audit-ignore
    darkHex: "#A6BEE8", // audit-ignore
    role: "Metadata, field labels, helper text",
  },
  {
    token: "--ink-muted",
    lightHex: "#4A6299", // audit-ignore
    darkHex: "#83A0D4", // audit-ignore
    role: "Index numbers, coordinates, placeholders",
  },
  {
    token: "--border-default",
    lightHex: "#5975B5", // audit-ignore
    darkHex: "#5D81C9", // audit-ignore
    role: "1px structural & control border",
  },
  {
    token: "--border-strong",
    lightHex: "#0F2159", // audit-ignore
    darkHex: "#8EB4F5", // audit-ignore
    role: "Active/hover border & modal frame",
  },
  {
    token: "--status-success",
    lightHex: "#0E6B47", // audit-ignore
    darkHex: "#4ADE80", // audit-ignore
    role: "Verified / CLI available stamp",
  },
  {
    token: "--status-warning",
    lightHex: "#9A4D00", // audit-ignore
    darkHex: "#FBBF24", // audit-ignore
    role: "Caution / queued warning stamp",
  },
  {
    token: "--status-danger",
    lightHex: "#B91C1C", // audit-ignore
    darkHex: "#F87171", // audit-ignore
    role: "Validation error / destructive action",
  },
];

export function StyleguidePage({
  theme,
  onToggleTheme,
  onBackToDashboard,
}: StyleguidePageProps) {
  const [lastAction, setLastAction] = useState("Ready for interactive test.");
  const [activeSpecimenTab, setActiveSpecimenTab] = useState<
    "spec" | "pipeline" | "audit"
  >("spec");
  const [endpointUrl, setEndpointUrl] = useState("http://127.0.0.1:3000/api/health");
  const [forceError, setForceError] = useState(false);
  const [selectedEngine, setSelectedEngine] = useState("rust-native");
  const [stripExif, setStripExif] = useState(true);
  const [progressValue, setProgressValue] = useState(68);
  const [stateVariant, setStateVariant] = useState<StatePlateVariant>("empty");
  const [modalOpen, setModalOpen] = useState(false);
  const [activeFilter, setActiveFilter] = useState<"all" | "rust" | "cli">("all");
  const [miniAlgo, setMiniAlgo] = useState<"blake3" | "sha256">("blake3");
  const [miniRunCount, setMiniRunCount] = useState(0);

  const urlInvalid =
    forceError ||
    (endpointUrl.trim().length > 0 &&
      !/^https?:\/\/.+/i.test(endpointUrl.trim()));

  return (
    <div className="space-y-8 pb-10">
      {/* BLOCK 1: Theme Header & Atmosphere Banner */}
      <BlueprintFrame
        crosshairs
        emphasis="strong"
        index="SHEET 00"
        title="DEVBOX // COBALT BLUEPRINT SPECIFICATION"
        specTag={theme === "light" ? "LIGHT PAPER" : "DARK CYANOTYPE"}
        headerRight={
          <div className="flex flex-wrap items-center gap-2">
            <SpecStamp tone="accent" pill>
              SPEC V2.0
            </SpecStamp>
            <Button variant="secondary" size="sm" onClick={onToggleTheme}>
              Switch to {theme === "light" ? "Dark Cyanotype" : "Light Paper"}
            </Button>
            <Button variant="primary" size="sm" onClick={onBackToDashboard}>
              Open Dashboard
            </Button>
          </div>
        }
        bodyClassName="p-5 sm:p-7"
      >
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-12 lg:items-end">
          <div className="space-y-3 lg:col-span-8">
            <div className="flex flex-wrap items-center gap-3">
              <BracketTag tone="accent">ARCHETYPE: SWISS TECHNICAL BLUEPRINT</BracketTag>
              <BracketTag tone="muted">127.0.0.1:3000</BracketTag>
            </div>
            <h1
              className="text-[clamp(1.65rem,3vw,2.5rem)] leading-[1.08] font-bold tracking-[-0.025em] uppercase"
              style={{ color: "var(--accent-primary)" }}
            >
              DEVBOX DESIGN SYSTEM &amp; COMPONENT SPECIMEN
            </h1>
            <p
              className="max-w-[64ch] text-base leading-relaxed"
              style={{ color: "var(--ink-secondary)" }}
            >
              Monochrome cobalt ink on cool architectural drafting paper (Light)
              and deep cyanotype paper (Dark). Sharp 0px geometry, 1px hairline
              grids, and locally bundled IBM Plex typography built for high-density
              local engineering utilities.
            </p>
          </div>

          <div className="lg:col-span-4">
            <TitleBlockTable
              cells={[
                { label: "STYLE DIAL", value: "E2 / R2 / M1" },
                { label: "RADIUS LAW", value: "0PX SHARP" },
                { label: "FONT STACK", value: "IBM PLEX SANS + MONO", span: 2 },
                { label: "CONTRAST GATE", value: "WCAG AA >= 4.5:1" },
                { label: "MODE SUPPORT", value: "LIGHT + DARK" },
              ]}
            />
          </div>
        </div>
      </BlueprintFrame>

      {/* BLOCK 2: Semantic Color Swatches & Contrast Proof */}
      <section className="space-y-4">
        <RulerDivider
          index="01"
          label="SEMANTIC COLOR SWATCHES & CONTRAST PROOF"
          meta="DESIGN-TOKENS.CSS"
        />

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {SURFACE_SWATCHES.map((swatch) => {
            const hex = theme === "light" ? swatch.lightHex : swatch.darkHex;
            const inkPrimary =
              swatch.sampleInk === "on-accent"
                ? "var(--accent-on-primary)"
                : "var(--ink-primary)";
            const inkSecondary =
              swatch.sampleInk === "on-accent"
                ? "var(--accent-on-primary)"
                : "var(--ink-secondary)";

            return (
              <div
                key={swatch.token}
                className="border p-4"
                style={{
                  backgroundColor: `var(${swatch.token})`,
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-baseline justify-between gap-2 font-mono text-xs">
                  <span className="font-semibold" style={{ color: inkPrimary }}>
                    {swatch.token}
                  </span>
                  <span className="tabular-nums" style={{ color: inkSecondary }}>
                    {hex}
                  </span>
                </div>
                <p
                  className="mt-3 text-sm font-semibold"
                  style={{ color: inkPrimary }}
                >
                  Primary Ink Readability Sample
                </p>
                <p className="mt-1 text-xs" style={{ color: inkSecondary }}>
                  Secondary ink proof: {swatch.role}
                </p>
              </div>
            );
          })}
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {INK_BORDER_SWATCHES.map((swatch) => {
            const hex = theme === "light" ? swatch.lightHex : swatch.darkHex;
            return (
              <div
                key={swatch.token}
                className="flex items-center gap-3 border p-3"
                style={{
                  backgroundColor: "var(--surface-card)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div
                  className="h-10 w-10 shrink-0 border"
                  style={{
                    backgroundColor: `var(${swatch.token})`,
                    borderColor: "var(--border-default)",
                  }}
                  aria-hidden="true"
                />
                <div className="min-w-0">
                  <p
                    className="truncate font-mono text-xs font-semibold"
                    style={{ color: "var(--ink-primary)" }}
                  >
                    {swatch.token}
                  </p>
                  <p
                    className="font-mono text-[11px] tabular-nums"
                    style={{ color: "var(--ink-muted)" }}
                  >
                    {hex}
                  </p>
                  <p
                    className="mt-0.5 text-xs"
                    style={{ color: "var(--ink-secondary)" }}
                  >
                    {swatch.role}
                  </p>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* BLOCK 3: Typography Scale & Pairing Specimen */}
      <section className="space-y-4">
        <RulerDivider
          index="02"
          label="TYPOGRAPHY SCALE & PAIRING SPECIMEN"
          meta="OFFLINE @FONTSOURCE"
        />

        <BlueprintFrame
          index="TYPE"
          title="IBM PLEX SANS + IBM PLEX MONO HIERARCHY"
          specTag="TABULAR-NUMS"
        >
          <div
            className="divide-y"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <div className="grid grid-cols-1 gap-2 py-4 md:grid-cols-12 md:items-baseline">
              <div
                className="font-mono text-xs uppercase md:col-span-3"
                style={{ color: "var(--ink-muted)" }}
              >
                HERO SHEET / 700
              </div>
              <div
                className="text-[clamp(1.5rem,2.6vw,2.25rem)] leading-[1.1] font-bold tracking-[-0.025em] uppercase md:col-span-9"
                style={{ color: "var(--accent-primary)" }}
              >
                BLUEPRINT WORKBENCH 001
              </div>
            </div>

            <div className="grid grid-cols-1 gap-2 py-4 md:grid-cols-12 md:items-baseline">
              <div
                className="font-mono text-xs uppercase md:col-span-3"
                style={{ color: "var(--ink-muted)" }}
              >
                H1 TOOL VIEW / 700
              </div>
              <div
                className="text-2xl leading-[1.2] font-bold tracking-[-0.02em] md:col-span-9"
                style={{ color: "var(--ink-primary)" }}
              >
                01 / Discovery Inbox &amp; Local Indexing
              </div>
            </div>

            <div className="grid grid-cols-1 gap-2 py-4 md:grid-cols-12 md:items-baseline">
              <div
                className="font-mono text-xs uppercase md:col-span-3"
                style={{ color: "var(--ink-muted)" }}
              >
                H2 PLATE HEADER / 600
              </div>
              <div
                className="text-lg leading-[1.25] font-semibold tracking-[-0.01em] md:col-span-9"
                style={{ color: "var(--ink-primary)" }}
              >
                Pure-Rust Parallel Image Pipeline &amp; Color-Layer Vectorizer
              </div>
            </div>

            <div className="grid grid-cols-1 gap-2 py-4 md:grid-cols-12 md:items-baseline">
              <div
                className="font-mono text-xs uppercase md:col-span-3"
                style={{ color: "var(--ink-muted)" }}
              >
                BODY PROSE / 400 (62CH)
              </div>
              <p
                className="max-w-[62ch] text-[0.9375rem] leading-[1.6] md:col-span-9"
                style={{ color: "var(--ink-primary)" }}
              >
                DevBox binds strictly to 127.0.0.1 and runs pure-Rust utilities
                alongside validated external CLI tools. Files remain on your
                machine, temporary uploads expire automatically, and secrets stay
                isolated inside Windows Credential Manager.
              </p>
            </div>

            <div className="grid grid-cols-1 gap-2 py-4 md:grid-cols-12 md:items-baseline">
              <div
                className="font-mono text-xs uppercase md:col-span-3"
                style={{ color: "var(--ink-muted)" }}
              >
                MONO SPEC / TABULAR
              </div>
              <div
                className="flex flex-wrap items-center gap-4 font-mono text-xs tabular-nums md:col-span-9"
                style={{ color: "var(--ink-secondary)" }}
              >
                <span>[ HOST: 127.0.0.1:3000 ]</span>
                <span>BLAKE3: 9F86D081884C7D65</span>
                <span>MEM: 46.06 MIB</span>
                <span>LATENCY: 29 MS</span>
              </div>
            </div>
          </div>
        </BlueprintFrame>
      </section>

      {/* BLOCK 4: Surface, Border, Shadow & Code-Native Assets */}
      <section className="space-y-4">
        <RulerDivider
          index="03"
          label="SURFACE, BORDER & CODE-NATIVE BLUEPRINT MECHANICS"
          meta="ZERO BLUR / 0PX RADIUS"
        />

        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-4">
          <div
            className="border p-4"
            style={{
              backgroundColor: "var(--surface-card)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <BracketTag tone="muted">DEFAULT PLATE</BracketTag>
            <p
              className="mt-2 text-sm font-semibold"
              style={{ color: "var(--ink-primary)" }}
            >
              --surface-card
            </p>
            <p
              className="mt-1 text-xs"
              style={{ color: "var(--ink-secondary)" }}
            >
              1px solid --border-subtle hairline, 0px corners, calm drafting print.
            </p>
          </div>

          <div
            className="border p-4"
            style={{
              backgroundColor: "var(--surface-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <BracketTag tone="muted">INPUT &amp; HEADER WELL</BracketTag>
            <p
              className="mt-2 text-sm font-semibold"
              style={{ color: "var(--ink-primary)" }}
            >
              --surface-elevated
            </p>
            <p
              className="mt-1 text-xs"
              style={{ color: "var(--ink-secondary)" }}
            >
              Subtle blueprint tint separating interactive controls and headers.
            </p>
          </div>

          <div
            className="bp-hatch-surface border p-4"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <BracketTag tone="primary">HATCHED SPEC WELL</BracketTag>
            <p
              className="mt-2 text-sm font-semibold"
              style={{ color: "var(--ink-primary)" }}
            >
              .bp-hatch-surface
            </p>
            <p
              className="mt-1 text-xs"
              style={{ color: "var(--ink-secondary)" }}
            >
              Diagonal blueprint hatch inspired by 210 CODE MATRIX for empty/drop
              zones.
            </p>
          </div>

          <div
            className="relative border-2 p-4"
            style={{
              backgroundColor: "var(--surface-card)",
              borderColor: "var(--accent-primary)",
            }}
          >
            <div className="flex items-center justify-between gap-2">
              <SpecStamp tone="accent">SELECTED</SpecStamp>
              <span
                className="font-mono text-xs font-bold"
                style={{ color: "var(--accent-primary)" }}
              >
                04
              </span>
            </div>
            <p
              className="mt-2 text-sm font-semibold"
              style={{ color: "var(--ink-primary)" }}
            >
              Active Blueprint Frame
            </p>
            <p
              className="mt-1 text-xs"
              style={{ color: "var(--ink-secondary)" }}
            >
              2px solid --accent-primary perimeter lock with crisp status stamp.
            </p>
          </div>
        </div>
      </section>

      {/* BLOCK 5: Interactive Component Kit Matrix */}
      <section className="space-y-4">
        <RulerDivider
          index="04"
          label="INTERACTIVE COMPONENT KIT MATRIX"
          meta="SRC/COMPONENTS/UI/"
        />

        <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
          {/* Buttons & Tabs */}
          <BlueprintFrame
            index="04-A"
            title="BUTTONS, TABS & FILTER CONTROLS"
            specTag="MIN 44PX HIT TARGET"
          >
            <div className="space-y-5">
              <div className="space-y-2">
                <p
                  className="font-mono text-xs uppercase"
                  style={{ color: "var(--ink-muted)" }}
                >
                  BUTTON HIERARCHY
                </p>
                <div className="flex flex-wrap items-center gap-2.5">
                  <Button
                    variant="primary"
                    onClick={() => setLastAction("Primary CTA clicked.")}
                  >
                    Run Conversion
                  </Button>
                  <Button
                    variant="secondary"
                    onClick={() => setLastAction("Secondary action clicked.")}
                  >
                    Copy Output
                  </Button>
                  <Button
                    variant="danger"
                    onClick={() => setLastAction("Destructive action armed.")}
                  >
                    Purge Temp
                  </Button>
                  <Button
                    variant="ghost"
                    onClick={() => setLastAction("Ghost link action clicked.")}
                  >
                    [ INSPECT ]
                  </Button>
                  <Button variant="secondary" disabled>
                    Disabled
                  </Button>
                </div>
                <p
                  className="font-mono text-xs"
                  style={{ color: "var(--ink-secondary)" }}
                >
                  Event log: {lastAction}
                </p>
              </div>

              <div className="space-y-2">
                <p
                  className="font-mono text-xs uppercase"
                  style={{ color: "var(--ink-muted)" }}
                >
                  CONNECTED SPECIFICATION TABS
                </p>
                <Tabs
                  ariaLabel="Specimen view tabs"
                  activeId={activeSpecimenTab}
                  onChange={setActiveSpecimenTab}
                  items={[
                    { id: "spec", index: "01", label: "Blueprint Spec" },
                    { id: "pipeline", index: "02", label: "CLI Pipeline" },
                    { id: "audit", index: "03", label: "Contrast Audit" },
                  ]}
                />
                <p
                  className="border p-3 font-mono text-xs"
                  style={{
                    borderColor: "var(--border-subtle)",
                    backgroundColor: "var(--surface-muted)",
                    color: "var(--ink-primary)",
                  }}
                >
                  Active tab payload:{" "}
                  {activeSpecimenTab === "spec"
                    ? "01 // Sharp 0px drafting frame + monochrome cobalt tokens"
                    : activeSpecimenTab === "pipeline"
                      ? "02 // Command::arg() isolated child-process orchestration"
                      : "03 // WCAG AA verified >= 4.5:1 across light and dark modes"}
                </p>
              </div>

              <div className="space-y-2">
                <p
                  className="font-mono text-xs uppercase"
                  style={{ color: "var(--ink-muted)" }}
                >
                  FILTER TOGGLES &amp; STAMPS
                </p>
                <div className="flex flex-wrap items-center gap-2">
                  {(["all", "rust", "cli"] as const).map((filter) => (
                    <Button
                      key={filter}
                      variant={activeFilter === filter ? "primary" : "secondary"}
                      size="sm"
                      aria-pressed={activeFilter === filter}
                      onClick={() => setActiveFilter(filter)}
                    >
                      {filter === "all"
                        ? "ALL MODULES"
                        : filter === "rust"
                          ? "PURE RUST"
                          : "CLI ORCHESTRATOR"}
                    </Button>
                  ))}
                </div>
                <div className="flex flex-wrap items-center gap-2 pt-1">
                  <SpecStamp tone="success">[OK] AVAILABLE</SpecStamp>
                  <SpecStamp tone="warning">[WARN] QUEUED</SpecStamp>
                  <SpecStamp tone="danger">[ERR] MISSING</SpecStamp>
                  <SpecStamp tone="accent" pill>
                    LOCAL-FIRST
                  </SpecStamp>
                  <BracketTag tone="primary">127.0.0.1</BracketTag>
                </div>
              </div>
            </div>
          </BlueprintFrame>

          {/* Form Controls */}
          <BlueprintFrame
            index="04-B"
            title="FORM CONTROLS & INLINE VALIDATION"
            specTag="ARIA-INVALID + DESCRIBEDBY"
          >
            <div className="space-y-4">
              <Field
                id="sg-endpoint"
                label="Local Endpoint URL"
                hint="http:// or https://"
                error={
                  urlInvalid
                    ? "Enter a valid http:// or https:// local URL."
                    : undefined
                }
                required
              >
                <Input
                  id="sg-endpoint"
                  value={endpointUrl}
                  onChange={(e) => {
                    setEndpointUrl(e.target.value);
                    if (forceError) setForceError(false);
                  }}
                  hasError={urlInvalid}
                  aria-describedby={urlInvalid ? "sg-endpoint-error" : undefined}
                  placeholder="http://127.0.0.1:3000/api/health"
                />
              </Field>

              <div className="flex flex-wrap items-center gap-2">
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => setForceError((v) => !v)}
                >
                  {forceError ? "Clear Error State" : "Test Validation Error"}
                </Button>
              </div>

              <Field id="sg-engine" label="Execution Engine">
                <Select
                  id="sg-engine"
                  value={selectedEngine}
                  onChange={(e) => setSelectedEngine(e.target.value)}
                >
                  <option value="rust-native">Pure Rust (rayon parallel)</option>
                  <option value="soffice">LibreOffice Headless (soffice)</option>
                  <option value="ffmpeg">FFmpeg Media Orchestrator</option>
                </Select>
              </Field>

              <Checkbox
                id="sg-strip-exif"
                checked={stripExif}
                onChange={(e) => setStripExif(e.target.checked)}
                label="Strip EXIF & camera metadata on output"
                description="Re-encodes fresh pixel buffers before writing temp artifact"
              />
            </div>
          </BlueprintFrame>

          {/* Progress, States & Overlay Modal */}
          <BlueprintFrame
            index="04-C"
            title="SEGMENTED SCALE BAR & UI STATES (R-27)"
            specTag="EMPTY / LOADING / ERROR"
          >
            <div className="space-y-5">
              <div className="space-y-2.5">
                <SegmentedScaleBar
                  label="Batch Vectorize Progress"
                  value={progressValue}
                  detail={`${Math.round((progressValue / 100) * 12)} / 12 files`}
                />
                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => setProgressValue((v) => Math.max(0, v - 10))}
                  >
                    -10%
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => setProgressValue((v) => Math.min(100, v + 10))}
                  >
                    +10%
                  </Button>
                </div>
              </div>

              <div className="space-y-3">
                <div className="flex flex-wrap items-center gap-2">
                  {(["empty", "loading", "error"] as const).map((variant) => (
                    <Button
                      key={variant}
                      variant={stateVariant === variant ? "primary" : "secondary"}
                      size="sm"
                      onClick={() => setStateVariant(variant)}
                    >
                      State: {variant.toUpperCase()}
                    </Button>
                  ))}
                </div>

                {stateVariant === "empty" && (
                  <StatePlate
                    variant="empty"
                    title="No background jobs queued"
                    description="Start a YouTube download, FFmpeg job, or AI upscale to stream real-time SSE progress here."
                    action={
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => setStateVariant("loading")}
                      >
                        Preview Loading
                      </Button>
                    }
                  />
                )}
                {stateVariant === "loading" && (
                  <StatePlate
                    variant="loading"
                    title="Probing local CLI binaries"
                    description="Checking configured paths for ffmpeg, yt-dlp, pandoc, soffice, and realesrgan-ncnn-vulkan."
                  />
                )}
                {stateVariant === "error" && (
                  <StatePlate
                    variant="error"
                    title="Temp directory write denied"
                    description="Verify permissions on %LOCALAPPDATA%\\DevBox\\tmp or override --data-dir when starting devbox."
                    action={
                      <Button
                        variant="danger"
                        size="sm"
                        onClick={() => setStateVariant("empty")}
                      >
                        Reset Specimen
                      </Button>
                    }
                  />
                )}
              </div>
            </div>
          </BlueprintFrame>

          {/* Accessible Native Dialog Modal */}
          <BlueprintFrame
            index="04-D"
            title="ACCESSIBLE DIALOG OVERLAY"
            specTag="NATIVE <DIALOG> + ESC CLOSE"
          >
            <div className="space-y-4">
              <p
                className="text-sm leading-relaxed"
                style={{ color: "var(--ink-secondary)" }}
              >
                Modals use the native HTML <code>&lt;dialog&gt;</code> element
                with a 2px strong blueprint frame, zero-blur hard technical offset,
                Escape key dismissal, and automatic focus restoration to the
                trigger button.
              </p>

              <div className="flex flex-wrap items-center gap-3">
                <Button variant="primary" onClick={() => setModalOpen(true)}>
                  Open Specification Dialog
                </Button>
                <BracketTag tone="muted">PRESS ESC TO DISMISS</BracketTag>
              </div>
            </div>
          </BlueprintFrame>
        </div>
      </section>

      {/* BLOCK 6: Mini-Section Composition Test */}
      <section className="space-y-4">
        <RulerDivider
          index="05"
          label="MINI-SECTION COMPOSITION TEST"
          meta="REAL PROPORTION CHECK"
        />

        <BlueprintFrame
          crosshairs
          index="02 // HASH & CHECKSUM"
          title="LOCAL ARTIFACT VERIFICATION PLATE"
          specTag="PURE RUST / STREAMING"
          headerRight={<SpecStamp tone="success">[OK] READY</SpecStamp>}
        >
          <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
            <div className="space-y-4 lg:col-span-7">
              <div className="space-y-1">
                <h3
                  className="text-lg font-bold tracking-[-0.015em]"
                  style={{ color: "var(--ink-primary)" }}
                >
                  Verify binary integrity without uploading files
                </h3>
                <p
                  className="max-w-[60ch] text-sm leading-relaxed"
                  style={{ color: "var(--ink-secondary)" }}
                >
                  Streams local uploads in constant memory and computes
                  cryptographic digests directly in Rust. Switch algorithms below
                  to preview live composition balance.
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <Tabs
                  ariaLabel="Checksum algorithm"
                  activeId={miniAlgo}
                  onChange={setMiniAlgo}
                  items={[
                    { id: "blake3", index: "A1", label: "BLAKE3" },
                    { id: "sha256", index: "A2", label: "SHA-256" },
                  ]}
                />
                <Button
                  variant="primary"
                  onClick={() => setMiniRunCount((c) => c + 1)}
                >
                  Simulate Digest Run
                </Button>
              </div>

              <div
                className="border p-3 font-mono text-xs tabular-nums"
                style={{
                  borderColor: "var(--border-subtle)",
                  backgroundColor: "var(--surface-muted)",
                  color: "var(--ink-primary)",
                }}
              >
                <div
                  className="text-[11px] uppercase"
                  style={{ color: "var(--ink-muted)" }}
                >
                  SPECIMEN DIGEST PREVIEW (RUNS: {miniRunCount})
                </div>
                <div className="mt-1 break-all">
                  {miniAlgo === "blake3"
                    ? "blake3: af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
                    : "sha256: e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"}
                </div>
              </div>
            </div>

            <div className="space-y-4 lg:col-span-5">
              <TitleBlockTable
                cells={[
                  { label: "ENGINE", value: "PURE RUST" },
                  { label: "MEMORY", value: "O(1) STREAM" },
                  { label: "ALGORITHM", value: miniAlgo.toUpperCase() },
                  { label: "BINDING", value: "127.0.0.1" },
                ]}
              />
              <SegmentedScaleBar
                label="Buffer Read Throughput"
                value={miniAlgo === "blake3" ? 94 : 62}
                detail={miniAlgo === "blake3" ? "BLAKE3 SIMD" : "SHA-256"}
              />
            </div>
          </div>
        </BlueprintFrame>
      </section>

      <Modal
        open={modalOpen}
        onClose={() => setModalOpen(false)}
        index="DLG-01"
        title="BLUEPRINT DIALOG SPECIMEN"
        specTag="FOCUS RESTORE"
        footer={
          <>
            <Button variant="secondary" onClick={() => setModalOpen(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                setLastAction("Dialog confirmed cleanly.");
                setModalOpen(false);
              }}
            >
              Confirm Spec
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <p className="text-sm leading-relaxed" style={{ color: "var(--ink-primary)" }}>
            This dialog inherits the exact Cobalt Blueprint grammar: 2px strong
            ink border, 0px architectural corners, flat 4px offset shadow with
            zero blur, and keyboard Escape support.
          </p>
          <TitleBlockTable
            cells={[
              { label: "ELEMENT", value: "<dialog>" },
              { label: "DISMISSAL", value: "ESC / BACKDROP" },
            ]}
          />
        </div>
      </Modal>
    </div>
  );
}
