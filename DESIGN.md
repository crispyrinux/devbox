# DESIGN.md: DevBox Utilitarian Workbench

## Design Read

Reading this as: personal local developer workbench for a systems/backend engineer, in a utilitarian technical instrument style, dial ENERGY 2 / RHYTHM 2 / MOTION 1.

## Visual Identity & Rationale (R-31)

- **Style concept (Utilitarian Workbench):** DevBox is a local engineering instrument used every day on a laptop. Surfaces stay calm, high-contrast, and information-dense so URLs, CLI versions, and notes remain immediately scannable without visual noise.
- **Color palette rationale:** Warm paper in light mode reduces screen glare during daytime reading, while matte charcoal in dark mode supports long evening coding sessions; a single oxidized copper accent marks primary submission and active workspace navigation without turning every control bright.
- **Layout rationale:** No generic stat-card-plus-chart shell. The primary screen puts the URL capture bar directly above the searchable Discovery Inbox list because saving and triaging links is the main action on that screen. The System & Tools screen puts the live CLI probe table, temp directory controls, and active/planned tool registry in one structured view.
- **Typography rationale:** `IBM Plex Sans` gives neutral technical legibility for labels and descriptions, while `IBM Plex Mono` with `tabular-nums` aligns GitHub stars, URLs, ports, byte sizes, and CLI version strings cleanly. Both fonts are bundled locally via `@fontsource` so the app never depends on external font CDNs.
- **Elevation & border rationale:** Crisp `1px` borders define hierarchy and grouping on flat surfaces instead of floating drop shadows, blur, or glow effects.
- **Radius scale rationale:** Small, disciplined corner radii (`2px` tags, `4px` inputs and buttons, `6px` panels) match a precision workbench and avoid pill-everything clutter.
- **Motion rationale:** `MOTION 1` restricts movement to crisp hover and focus transitions (`120ms` color/border changes) with zero continuous loops or decorative bounce.

## Color Tokens (WCAG AA Verified)

Active palette stays within 2 core neutral surfaces, 1 ink pair, and 1 accent color (`R-29`), plus semantic status indicators paired with text labels.

### Light Theme (`:root` / `[data-theme="light"]`)

| Token | Value | Purpose | Contrast check |
| :--- | :--- | :--- | :--- |
| `--bg-canvas` | `#FAF7F2` | Primary page canvas (warm paper) | Base |
| `--bg-surface` | `#F3EEE6` | Secondary panel / header surface | Base |
| `--bg-elevated` | `#FFFFFF` | Input fields & active item surface | Base |
| `--text-primary` | `#1C1917` | Primary headings, titles, values | 16.37:1 on canvas, 15.14:1 on surface |
| `--text-secondary` | `#57534E` | Metadata labels, descriptions | 7.14:1 on canvas, 6.61:1 on surface |
| `--border-default` | `#8B8278` | Interactive borders & dividers | 3.53:1 non-text on canvas |
| `--border-subtle` | `#D6CFC5` | Structural row dividers | Subtle divider |
| `--accent-primary` | `#9A3412` | Primary CTA, active tab indicator | 6.84:1 on canvas |
| `--accent-ink` | `#FAF7F2` | Text inside primary CTA | 6.84:1 on accent |
| `--status-ok` | `#166534` | Available CLI / enriched indicator | 6.67:1 on canvas |
| `--status-err` | `#B91C1C` | Error state / destructive confirm | 6.05:1 on canvas |
| `--focus-ring` | `#9A3412` | Keyboard `:focus-visible` outline | 6.84:1 on canvas |

### Dark Theme (`[data-theme="dark"]`)

| Token | Value | Purpose | Contrast check |
| :--- | :--- | :--- | :--- |
| `--bg-canvas` | `#141413` | Primary page canvas (matte charcoal) | Base |
| `--bg-surface` | `#1E1D1B` | Secondary panel / header surface | Base |
| `--bg-elevated` | `#262522` | Input fields & active item surface | Base |
| `--text-primary` | `#F5F2EB` | Primary headings, titles, values | 16.49:1 on canvas, 15.07:1 on surface |
| `--text-secondary` | `#A8A29E` | Metadata labels, descriptions | 7.31:1 on canvas, 6.68:1 on surface |
| `--border-default` | `#6B6660` | Interactive borders & dividers | 3.24:1 non-text on canvas |
| `--border-subtle` | `#32302C` | Structural row dividers | Subtle divider |
| `--accent-primary` | `#EA7D35` | Primary CTA, active tab indicator | 6.57:1 on canvas |
| `--accent-ink` | `#141413` | Text inside primary CTA | 6.57:1 on accent |
| `--status-ok` | `#4ADE80` | Available CLI / enriched indicator | 10.58:1 on canvas |
| `--status-err` | `#F87171` | Error state / destructive confirm | 6.66:1 on canvas |
| `--focus-ring` | `#EA7D35` | Keyboard `:focus-visible` outline | 6.57:1 on canvas |

## Accessibility & Responsive Rules

- Both Light and Dark themes are supported via a top-bar toggle persisted in `localStorage` and initialized from `prefers-color-scheme`.
- All interactive controls keep a visible `:focus-visible` outline (`2px solid var(--focus-ring)`, `outline-offset: 2px`) and minimum `44px` tap target height on touch/narrow viewports.
- Layout reflows cleanly across mobile (`375px`), tablet (`768px`), and desktop (`1280px`) with zero horizontal overflow.
- Status signals always combine text and/or symbolic markers (`[OK]`, `[MISSING]`, `[FAILED]`), never color alone.
