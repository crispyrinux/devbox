# DESIGN.md: DevBox Cobalt Blueprint Specification

## Design Read (Antislop Contract)

Reading this as: personal local-first developer workbench for a systems/backend engineer, styled as a Swiss architectural blueprint and technical specification sheet, dial **ENERGY 2 / RHYTHM 2 / MOTION 1**.

- **Purpose Test (R-07 Background Texture):** The ultra-faint blueprint coordinate matrix appears strictly on the outer `--surface-canvas` behind solid cards to echo the 7 drafting-sheet reference posters (`BLUEPRINT CAMERA_001`, `GRAPHIC DESIGN SPECIFICATION`, `GRID Studio`). All content panels, tables, code outputs, and form inputs sit on solid opaque surfaces (`--surface-card`, `--surface-elevated`) with zero grid lines behind body text.
- **Purpose Test (R-06 Typography):** `IBM Plex Sans` (`400`, `500`, `600`, `700`) provides Swiss neo-grotesk precision for architectural headings and UI controls, while `IBM Plex Mono` (`400`, `500`, `600`, `700`) with `tabular-nums` formats real engineering data (hashes, JWT claims, ports, byte counts, CLI versions, and indexed sheet numbers `01` to `15`). Both families are bundled locally via `@fontsource` so the single-binary `devbox.exe` stays 100% offline-capable.
- **Purpose Test (R-01 / R-29 Monochrome Cobalt Palette):** Active palette stays strictly within 1 monochrome blueprint cobalt hue family (deep ultramarine ink + electric cobalt accent) on neutral drafting paper (Light) or deep cyanotype paper (Dark), plus functional status tokens (`success`, `warning`, `danger`) always paired with explicit text stamps (`[OK]`, `[WARN]`, `[ERR]`).

---

## 1. Visual Theme & Atmosphere

- **Archetype / Reference Identity:** Swiss Technical Blueprint & Cobalt Drafting Specification (synthesized from `BLUEPRINT CAMERA_001`, `GRAPHIC DESIGN / SPECIFICATION`, `210 CODE MATRIX`, `ESCAPE`, `INCEPTION`, and `GRID Studio` reference posters).
- **Emotional Tone & Audience:** Crisp, authoritative, high-precision engineering instrument for a local systems developer. Feels like an architectural drafting plate and technical manual rather than a generic SaaS dashboard.
- **Spatial Rhythm & Density:** Two-region Swiss Architectural Shell: a calm `256px` sticky Left Index Rail on desktop (organizing all 15 tools into 5 clear groups with inline filter, collapsing to a labeled `Menu` slide-over drawer below `1024px`) paired with a slim `56px` single-row Top Specification Bar (`Ctrl+K` quick jump + breadcrumb + Light/Dark toggle) and a breathable `max-w-6xl` workspace canvas. Structural containers use whisper-quiet `1px solid var(--border-subtle)` hairlines, reserving stronger `--border-default` edges strictly for interactive controls and key frames.
- **Lighting & Materiality:** Flat matte drafting print on cool architectural paper (`#F4F7FC` Light) or deep cyanotype paper (`#081229` Dark). Zero blur, zero soft floating shadows, zero glassmorphism, zero multi-color gradients.

---

## 2. Color Tokens & State Derivation

All colors live exclusively in `web/src/styles/design-tokens.css`. Components and pages must reference CSS custom properties (or Tailwind `@theme` aliases) and never hardcode hex, `rgb()`, or `hsl()` literals.

### Light Theme: Cool Architectural Blueprint Paper (`:root`, `[data-theme="light"]`)

| Token | Hex | Role & Usage Rules | WCAG AA Contrast Check |
| :--- | :--- | :--- | :--- |
| `--surface-canvas` | `#F4F7FC` | Outer blueprint drafting sheet with subtle dot matrix | Base canvas |
| `--surface-card` | `#FFFFFF` | Primary technical sheet / panel / title-block surface | Base plate |
| `--surface-elevated` | `#F8FAFF` | Input fields, interactive wells, nested sub-cards | Base input |
| `--surface-muted` | `#E8EFFB` | Table headers, code wells, index rails, inactive tracks | Base muted |
| `--ink-primary` | `#0F2159` | Headlines, body copy, primary tabular data | `14.15:1` on canvas, `15.19:1` on card |
| `--ink-secondary` | `#334A85` | Supporting metadata, form labels, descriptions | `7.95:1` on canvas, `8.54:1` on card |
| `--ink-muted` | `#4A6299` | Index numerals (`01`), bracketed specs, disabled copy | `5.59:1` on canvas, `6.00:1` on card |
| `--accent-primary` | `#0B43DC` | Primary CTA fill, active tab fill, key focal display | `6.86:1` on canvas, `7.37:1` on card |
| `--accent-primary-hover` | `#0832AD` | Hover/pressed primary CTA fill | `10.14:1` with `--accent-on-primary` |
| `--accent-on-primary` | `#FFFFFF` | Text & icons inside `--accent-primary` controls | `7.37:1` on `--accent-primary` |
| `--accent-secondary` | `#1B54D9` | Segmented ticks, active callout lines, secondary markers | `6.33:1` on card |
| `--border-default` | `#5975B5` | Standard `1px` interactive & panel structural border | `4.22:1` on canvas, `4.53:1` on card |
| `--border-subtle` | `#C5D4EE` | Hairline inner grid dividers, table row rules | Structural hairline |
| `--border-strong` | `#0F2159` | Outer architectural sheet frame, active/hover edge | `15.19:1` on card |
| `--focus-ring` | `#0B43DC` | Keyboard `:focus-visible` outline (`2px solid`) | `6.86:1` on canvas |
| `--status-success` | `#0E6B47` | Available CLI / verified / completed stamp | `6.09:1` on canvas, `6.54:1` on card |
| `--status-warning` | `#9A4D00` | Caution / partial match / queued warning stamp | `5.69:1` on canvas, `6.11:1` on card |
| `--status-danger` | `#B91C1C` | Error banner, invalid state, destructive action | `6.03:1` on canvas, `6.47:1` on card |

### Dark Theme: Dark Cyanotype Blueprint (`[data-theme="dark"]`)

| Token | Hex | Role & Usage Rules | WCAG AA Contrast Check |
| :--- | :--- | :--- | :--- |
| `--surface-canvas` | `#081229` | Outer dark cyanotype drafting sheet | Base canvas |
| `--surface-card` | `#0D1B3B` | Primary technical panel / title-block surface | Base plate |
| `--surface-elevated` | `#132652` | Input fields, interactive wells, nested sub-cards | Base input |
| `--surface-muted` | `#102046` | Table headers, code wells, index rails | Base muted |
| `--ink-primary` | `#EEF4FF` | Chalk-white blueprint headings and body text | `16.85:1` on canvas, `15.38:1` on card |
| `--ink-secondary` | `#A6BEE8` | Luminous cyan-slate labels and descriptions | `9.88:1` on canvas, `9.02:1` on card |
| `--ink-muted` | `#83A0D4` | Index numerals, coordinates, ruler ticks | `7.04:1` on canvas, `6.42:1` on card |
| `--accent-primary` | `#4F8BFF` | Primary CTA fill, active tab fill | `5.73:1` on canvas, `5.23:1` on card |
| `--accent-primary-hover` | `#74A4FF` | Hover/pressed primary CTA fill | `7.66:1` with `--accent-on-primary` |
| `--accent-on-primary` | `#071024` | High-contrast dark ink on `--accent-primary` | `5.84:1` on `--accent-primary` |
| `--accent-secondary` | `#6CA0FF` | Segmented ticks, active drafting indicators | `6.56:1` on card |
| `--border-default` | `#5D81C9` | Standard `1px` interactive & panel structural border | `4.83:1` on canvas, `4.40:1` on card |
| `--border-subtle` | `#21396D` | Hairline inner grid dividers, table row rules | Structural hairline |
| `--border-strong` | `#8EB4F5` | Outer architectural frame, hover/active edge | `9.11:1` on canvas |
| `--focus-ring` | `#74A4FF` | Keyboard `:focus-visible` outline (`2px solid`) | `7.53:1` on canvas |
| `--status-success` | `#4ADE80` | Available CLI / verified / completed stamp | `10.68:1` on canvas, `9.74:1` on card |
| `--status-warning` | `#FBBF24` | Caution / partial match / queued warning stamp | `11.14:1` on canvas, `10.17:1` on card |
| `--status-danger` | `#F87171` | Error banner, invalid state, destructive action | `6.73:1` on canvas, `6.14:1` on card |

### State Derivation Formula
- **Hover:** Crisp border escalation from `--border-default` to `--border-strong` (or `--accent-primary`) and flat tint shift to `--surface-muted` over `120ms`. Primary CTA shifts from `--accent-primary` to `--accent-primary-hover`. Zero blur shadow bloom.
- **Active / Pressed:** Sharp `1px` mechanical press (`translateY(1px)`) and instant border lock to `--border-strong`.
- **Selected Tab / Item:** Solid `--accent-primary` fill with `--accent-on-primary` ink and `1px solid var(--accent-primary)` edge (or crisp `2px` bottom/left blueprint rule inside dense sub-tab strips).
- **Focus (`:focus-visible`):** `2px solid var(--focus-ring)` with `outline-offset: 2px`. Never suppress focus outlines.
- **Disabled:** `opacity: 0.55`, `cursor: not-allowed`, dashed border where appropriate, zero hover shift.

---

## 3. Typography System

Bundled locally via `@fontsource/ibm-plex-sans` (`400`, `500`, `600`, `700`) and `@fontsource/ibm-plex-mono` (`400`, `500`, `600`, `700`) for zero-CDN offline execution inside `devbox.exe`.

- **Display / Headings (`--font-display`):** `"IBM Plex Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif` (bold `700`, tight tracking `-0.025em`, geometric Swiss authority matching `GRID Studio` and `GRAPHIC DESIGN SPECIFICATION`).
- **Body & UI Controls (`--font-body`):** `"IBM Plex Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif`
- **Monospace / Technical Specs (`--font-mono`):** `"IBM Plex Mono", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`

| Tier | Size | Weight | Line Height | Tracking | Transform & Usage |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Hero / Sheet Title** | `clamp(1.5rem, 2.5vw, 2.25rem)` | `700` | `1.1` | `-0.025em` | Uppercase / Title-case blueprint sheet title (`DEVBOX`, styleguide banner) |
| **H1 (Tool View)** | `clamp(1.25rem, 1.8vw, 1.625rem)` | `700` | `1.2` | `-0.02em` | Tool workspace title paired with mono index (`01 / DISCOVERY INBOX`) |
| **H2 (Plate Header)** | `1.0625rem` (`17px`) | `600` | `1.25` | `-0.01em` | Panel / specification block header |
| **H3 (Sub-section)** | `0.9375rem` (`15px`) | `600` | `1.3` | `0` | Sub-panel labels, modal headers |
| **Body** | `0.9375rem` to `1rem` | `400` | `1.55` | `0` | Descriptions, notes, readable prose (max measure `68ch`) |
| **UI / Button / Input** | `0.875rem` to `0.9375rem` | `500` / `600` | `1.2` | `0.01em` | Form controls, tabs, buttons (`min-height: 44px`) |
| **Micro / Spec Tag** | `0.75rem` (`12px`) | `500` / `600` | `1.3` | `0.06em` | `--font-mono` uppercase bracketed tags (`[ 127.0.0.1 ]`), coordinates, table headers, `tabular-nums` |

---

## 4. Surface, Texture & Signature Assets Strategy

### A. Code-Native Surfaces & Graphics (CSS / Inline SVG)
1. **Blueprint Coordinate Canvas:** Subtle CSS radial-gradient dot grid (`24px x 24px`, `1px` crisp dots at `var(--grid-dot)`) applied exclusively on `body` / `--surface-canvas` so panels read like architectural plates laid over drafting paper.
2. **Registration Crosshairs (`+`) & Corner Ticks:** Minimal `1px` inline SVG or CSS pseudo-element `+` registration marks at the corners of major architectural frames (e.g., `TopBar` frame, `BlueprintSheet` / `TitleBlock`, and `/styleguide` specimens), inspired directly by Images 2 and 7.
3. **Architectural Title Block Table:** Collapsing `1px` bordered metadata grid (like Image 7 bottom-right) used for system status readouts, job specs, and styleguide specimen headers.
4. **Millimeter Scale Rule:** Repeating `1px` vertical tick-mark CSS linear-gradient rule (`6px` minor ticks, `12px` major ticks) used sparingly as a header/section divider on specification plates (Image 2).
5. **Bracketed Technical Tags:** Monospace `[ LABEL ]` wrappers (Image 1) and `01 /` numeric index prefixes (Images 4, 6, 7) for tool modules and workflow steps.
6. **Custom Sharp-Geometry SVG Icons:** `1.5px` stroke, miter/square linecaps (`strokeLinecap="square"`, `strokeLinejoin="miter"`), zero rounded cartoon icons and zero emoji icons.

### B. External / Generated Media Strategy
- DevBox is a local engineering dashboard: no stock photos, decorative 3D blobs, or fabricated product screenshots are used.
- Real user-uploaded media (QR codes, PDF page thumbnails, image preprocessing previews, SVG vector traces) are framed inside `0px`-corner `1px solid var(--border-default)` technical viewports with a subtle checkerboard/blueprint well when transparent.

---

## 5. Observed Reference Components

Concrete UI elements observed directly in the 7 uploaded posters to be built as reusable primitives in `web/src/components/ui/`:

1. **`BlueprintFrame` (Sheet & Registration Crosshairs):** Crisp `0px`-corner architectural sheet (`--surface-card`, `1px solid var(--border-default)`) with optional `+` corner registration ticks, indexed header strip (`01 // PANEL TITLE`), and right-aligned bracketed spec metadata (`[ LOCAL ]`).
2. **`TitleBlockTable` (Architectural Spec Grid):** Collapsing `1px`-bordered cell grid (from `GRID Studio` Image 7 & `INCEPTION` Image 6) displaying key/value specifications (`HOST`, `ACTIVE MODULE`, `CLI STATUS`, `STORAGE`) with uppercase mono labels and `tabular-nums` values.
3. **`BracketTag` & `SpecStamp`:** Monospace bracketed micro-labels (`[ 127.0.0.1 ]`, `[ READY ]` from `BLUEPRINT CAMERA_001`) plus optional `1px`-bordered pill outline stamps reserved strictly for short callout tags (`BECOME UNBOUND` / `SPEC V2` from Image 4) and real operational status markers (`[OK]`, `[MISSING]`, `[RUNNING]`).
4. **`BlueprintShell` & `CommandPalette` (Architectural Index Rail + `Ctrl+K`):** Sticky `256px` left specification rail grouping the 15 tools into 5 numbered sections (`01 Workflow` through `05 System`) with a `2px` cobalt active left indicator, inline filter input, mobile `Menu` slide-over drawer, slim `56px` top breadcrumb bar, and keyboard-navigable `Ctrl+K` tool jumper (`<dialog>`).
5. **`SegmentedScaleBar` (Blueprint Progress & Meter):** Discrete hairline-bordered progress track filled with crisp cobalt technical bars or hatched stripes (from `210 CODE MATRIX` Image 3 & `GRAPHIC DESIGN SPECIFICATION` Image 2) with explicit percentage readout.
6. **`RulerDivider`:** Hairline `1px` architectural divider with millimeter tick marks and an indexed section callout (`02 // COLOR SYSTEM`).

---

## 6. Component Grammar (Derivation Rules for ALL Unseen Components)

Every existing and future component (Buttons, Inputs, Selects, Modals, Tabs, Tables, Toasts, Empty/Loading/Error states) must follow these laws:

- **Container & Panel Law:** `background-color: var(--surface-card)`, `border: 1px solid var(--border-subtle)` (quiet Swiss hairline so dense tool workspaces stay airy and calm), `border-radius: var(--radius-surface)` (`0px`), padding `16px` (`mobile`) to `20px–24px` (`desktop`). Interactive controls and focal plates escalate to `1px solid var(--border-default)` (`>= 4.2:1` non-text contrast). Nested wells use `--surface-muted` with `1px solid var(--border-subtle)`.
- **Elevation & Shadow Law:** Strictly flat architectural drafting print (`--shadow-surface: none`). Hierarchy is expressed through surface contrast (`canvas` -> `card` -> `muted`), border strength (`--border-subtle` -> `--border-default` -> `--border-strong`), and structural hairlines. Dialogs/modals use a `2px solid var(--border-strong)` frame and `4px 4px 0 var(--border-strong)` hard technical offset (zero blur) to lift clearly above the backdrop.
- **Corner Radius Law:** `--radius-surface: 0px`, `--radius-control: 0px`, `--radius-badge: 0px` (sharp drafting geometry everywhere). A `9999px` pill border is permitted ONLY on explicit `SpecStamp` outline callouts (matching Image 4's hairline pill stamp) and never on buttons, cards, or inputs.
- **Button Hierarchy Law:**
  - *Primary:* Solid `--accent-primary` fill, `--accent-on-primary` ink, `1px solid var(--accent-primary)`, `0px` radius, `min-height: 44px`, `--font-body` weight `600`, hover shifts to `--accent-primary-hover`.
  - *Secondary:* `--surface-card` fill, `--ink-primary` ink, `1px solid var(--border-default)`, `0px` radius, `min-height: 44px`, hover switches border to `--border-strong` and fill to `--surface-muted`.
  - *Danger:* `--surface-card` fill, `--status-danger` ink, `1px solid var(--status-danger)`, `0px` radius, `min-height: 44px`, hover tint `--surface-muted`.
  - *Ghost / Link Action:* Bracketed mono or underlined `--accent-primary` text with `44px` hit target.
- **Form & Input Law:** Always render a visible `--font-mono` uppercase or semi-bold label above every field. Inputs and selects use `--surface-elevated`, `1px solid var(--border-default)`, `0px` radius, `min-height: 44px`, `15px`–`16px` font size. Error state sets `border-color: var(--status-danger)` and displays an inline `[ERR]` text message directly beneath the field.
- **Table & List Law:** `1px solid var(--border-subtle)` horizontal/vertical hairlines, `--surface-muted` uppercase `--font-mono` column headers (`12px`, `0.05em` tracking), `tabular-nums` alignment on all numeric/timestamp/byte columns, horizontal scroll container on mobile so pages never overflow.
- **Feedback & States Law (R-27):** Every data panel renders explicit, honest **Empty** (explaining why and giving the immediate next action), **Loading** (naming what is running), and **Error** (naming the failure and recovery step) plates framed inside `1px dashed var(--border-default)` or `1px solid var(--status-danger)`.
- **Iconography Law:** Sharp geometric inline SVG icons (`1.5px` stroke, square caps) only where meaningful; zero emoji icons; zero generic AI sparkle/rocket glyphs.
- **Motion Law (`MOTION 1`):** Snappy `120ms` `cubic-bezier(0.2, 0, 0, 1)` color and border transitions only. Zero floating/bouncing loops, zero decorative pulsing dots. Full `prefers-reduced-motion: reduce` disable rule.

---

## 7. UX, Layout & Stack Guardrails

- **Detected Stack:** `react` (`19.0`) + `vite` (`6.2`) + `typescript` (`5.7`) + `tailwindcss` (`4.1`) served statically by Rust `axum` (`rust-embed`).
- **Responsive Reflow (R-03):** Mobile-first breakpoints (`375px` phone, `768px` tablet, `1280px`–`1440px` desktop). Zero horizontal page overflow at all widths. Minimum `44x44px` touch targets with `>= 8px` gap between adjacent controls. Mobile navigation collapses cleanly into a compact toggleable blueprint index drawer (`Menu`) while keeping the active view title and theme switch visible.
- **Keyboard & Accessibility Rules (R-25, R-26, R-32, R-34):**
  - Every interactive element is reachable via `Tab` / `Shift+Tab`, activatable via `Enter` / `Space`, and shows a `2px solid var(--focus-ring)` `:focus-visible` indicator in both Light and Dark themes.
  - Modals use native `<dialog>` (or `role="dialog" aria-modal="true"`) with `Escape` close and opener focus restoration.
  - Status indicators always pair color with explicit text stamps (`[OK]`, `[MISSING]`, `[FAILED]`, `[RUNNING]`).

---

## 8. Banned Patterns (Anti-Drift & Anti-Slop)

- No raw hex, `rgb()`, `hsl()`, or `oklch()` literals in component or page `.tsx`/`.css` files outside `design-tokens.css`.
- No default Tailwind palette classes (`bg-slate-*`, `text-gray-*`, `border-zinc-*`, `bg-blue-*`, `bg-indigo-*`, `text-neutral-*`, etc.).
- No soft shadow or blur shadow utilities (`shadow-sm`, `shadow-md`, `shadow-lg`, `shadow-xl`, `shadow-2xl`).
- No glassmorphism or `backdrop-blur` utilities.
- No gradient backgrounds, radial glow orbs, or multi-color SaaS text gradients.
- No pill (`rounded-full`) or overly rounded (`rounded-xl`, `rounded-2xl`) buttons, inputs, cards, or modals.
- No emoji used as UI icons, no em dash (`—`) in UI copy, no fabricated statistics/testimonials, and no dead buttons or broken links.
