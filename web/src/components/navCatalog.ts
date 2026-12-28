export type ToolRouteId =
  | "inbox"
  | "jobs"
  | "logs"
  | "text/structured"
  | "text/jq"
  | "text/sql"
  | "text/regex"
  | "text/diff"
  | "text/time"
  | "crypto/hash"
  | "crypto/encode"
  | "crypto/ids"
  | "auth/jwt"
  | "auth/password"
  | "auth/certs"
  | "auth/keys"
  | "images/batch"
  | "images/vectorize"
  | "images/pixel-code"
  | "qr/generate"
  | "qr/scan"
  | "media/youtube"
  | "media/ffmpeg"
  | "docs/pdf-docx"
  | "docs/md-pdf"
  | "docs/markitdown"
  | "docs/pdf-utils"
  | "files/duplicates"
  | "files/rename"
  | "files/disk"
  | "network/ports"
  | "network/lan-drop"
  | "specialist/evm"
  | "specialist/glb"
  | "specialist/ocr"
  | "specialist/markdown-qa"
  | "ai"
  | "system"
  | "styleguide";

export interface NavToolEntry {
  id: ToolRouteId;
  code: string;
  label: string;
  shortLabel: string;
  groupId: string;
  groupIndex: string;
  groupLabel: string;
  description: string;
  keywords: string[];
}

export interface NavGroup {
  id: string;
  index: string;
  label: string;
  items: NavToolEntry[];
}

export const NAV_GROUPS: NavGroup[] = [
  {
    id: "workflow",
    index: "01",
    label: "Workflow",
    items: [
      {
        id: "inbox",
        code: "1-1",
        label: "Discovery Inbox",
        shortLabel: "Inbox",
        groupId: "workflow",
        groupIndex: "01",
        groupLabel: "Workflow",
        description: "Capture GitHub repos, SKILL.md links, and articles with local FTS5 search.",
        keywords: ["inbox", "links", "github", "skill", "bookmark", "tiktok", "instagram"],
      },
      {
        id: "jobs",
        code: "1-2",
        label: "Jobs & Queue",
        shortLabel: "Jobs",
        groupId: "workflow",
        groupIndex: "01",
        groupLabel: "Workflow",
        description: "Track concurrent background workers with live SSE progress and artifacts.",
        keywords: ["jobs", "queue", "sse", "progress", "background", "worker"],
      },
      {
        id: "logs",
        code: "1-3",
        label: "Activity Logs",
        shortLabel: "Logs",
        groupId: "workflow",
        groupIndex: "01",
        groupLabel: "Workflow",
        description: "Live in-memory server activity, job transitions, and redacted error stream.",
        keywords: ["logs", "console", "errors", "stream", "tracing", "debug"],
      },
    ],
  },
  {
    id: "dev-text",
    index: "02",
    label: "Dev & Text",
    items: [
      {
        id: "text/structured",
        code: "2-1",
        label: "JSON / YAML / TOML",
        shortLabel: "JSON/YAML",
        groupId: "dev-text",
        groupIndex: "02",
        groupLabel: "Dev & Text",
        description: "Format, minify, validate, and convert between JSON, YAML, and TOML.",
        keywords: ["json", "yaml", "toml", "format", "convert", "config"],
      },
      {
        id: "text/jq",
        code: "2-2",
        label: "jq Query",
        shortLabel: "jq",
        groupId: "dev-text",
        groupIndex: "02",
        groupLabel: "Dev & Text",
        description: "Evaluate jq-style filter pipelines against local JSON documents.",
        keywords: ["jq", "json", "query", "filter", "pipeline"],
      },
      {
        id: "text/sql",
        code: "2-3",
        label: "SQL Formatter",
        shortLabel: "SQL",
        groupId: "dev-text",
        groupIndex: "02",
        groupLabel: "Dev & Text",
        description: "Indent and normalize SQL queries with configurable dialect spacing.",
        keywords: ["sql", "format", "query", "database", "postgres"],
      },
      {
        id: "text/regex",
        code: "2-4",
        label: "Regex Tester",
        shortLabel: "Regex",
        groupId: "dev-text",
        groupIndex: "02",
        groupLabel: "Dev & Text",
        description: "Test regular expressions with ReDoS-bounded matching and capture inspection.",
        keywords: ["regex", "regexp", "match", "pattern", "capture"],
      },
      {
        id: "text/diff",
        code: "2-5",
        label: "Text Diff",
        shortLabel: "Diff",
        groupId: "dev-text",
        groupIndex: "02",
        groupLabel: "Dev & Text",
        description: "Compare two text blocks side-by-side at line or word granularity.",
        keywords: ["diff", "compare", "patch", "text"],
      },
      {
        id: "text/time",
        code: "2-6",
        label: "Time & Cron",
        shortLabel: "Time/Cron",
        groupId: "dev-text",
        groupIndex: "02",
        groupLabel: "Dev & Text",
        description: "Convert Unix timestamps across timezones and preview cron schedules.",
        keywords: ["time", "timestamp", "epoch", "cron", "timezone", "utc"],
      },
    ],
  },
  {
    id: "crypto-auth",
    index: "03",
    label: "Crypto & Auth",
    items: [
      {
        id: "crypto/hash",
        code: "3-1",
        label: "Hash & HMAC",
        shortLabel: "Hash",
        groupId: "crypto-auth",
        groupIndex: "03",
        groupLabel: "Crypto & Auth",
        description: "Compute MD5, SHA-256/512, BLAKE3, HMAC, and O(1) streaming file checksums.",
        keywords: ["hash", "hmac", "md5", "sha256", "sha512", "blake3", "checksum"],
      },
      {
        id: "crypto/encode",
        code: "3-2",
        label: "Encoding Codecs",
        shortLabel: "Encode",
        groupId: "crypto-auth",
        groupIndex: "03",
        groupLabel: "Crypto & Auth",
        description: "Encode and decode Base64, Base64URL, Hex, and URL percent strings.",
        keywords: ["base64", "hex", "url", "encode", "decode", "codec"],
      },
      {
        id: "crypto/ids",
        code: "3-3",
        label: "ID Generator",
        shortLabel: "IDs",
        groupId: "crypto-auth",
        groupIndex: "03",
        groupLabel: "Crypto & Auth",
        description: "Generate cryptographically random UUID v4/v7, ULID, and NanoID batches.",
        keywords: ["uuid", "ulid", "nanoid", "id", "guid", "random"],
      },
      {
        id: "auth/jwt",
        code: "3-4",
        label: "JWT Inspector",
        shortLabel: "JWT",
        groupId: "crypto-auth",
        groupIndex: "03",
        groupLabel: "Crypto & Auth",
        description: "Decode JWT headers/claims and verify HS, RS, ES, or EdDSA signatures locally.",
        keywords: ["jwt", "token", "oauth", "verify", "signature"],
      },
      {
        id: "auth/password",
        code: "3-5",
        label: "Bcrypt / Argon2",
        shortLabel: "Passwords",
        groupId: "crypto-auth",
        groupIndex: "03",
        groupLabel: "Crypto & Auth",
        description: "Hash and verify passwords locally using Bcrypt or Argon2id without logging secrets.",
        keywords: ["bcrypt", "argon2", "password", "hash", "verify"],
      },
      {
        id: "auth/certs",
        code: "3-6",
        label: "X.509 Certificates",
        shortLabel: "Certs",
        groupId: "crypto-auth",
        groupIndex: "03",
        groupLabel: "Crypto & Auth",
        description: "Inspect PEM certificate chains and generate self-signed local SAN certificates.",
        keywords: ["x509", "pem", "tls", "ssl", "certificate", "san"],
      },
      {
        id: "auth/keys",
        code: "3-7",
        label: "Keypair Generator",
        shortLabel: "Keypairs",
        groupId: "crypto-auth",
        groupIndex: "03",
        groupLabel: "Crypto & Auth",
        description: "Create ephemeral Ed25519, X25519, P-256, and RSA keypairs in PEM and JWK.",
        keywords: ["keypair", "ed25519", "x25519", "rsa", "jwk", "pem", "ssh"],
      },
    ],
  },
  {
    id: "media-visual",
    index: "04",
    label: "Media & Visual",
    items: [
      {
        id: "images/batch",
        code: "4-1",
        label: "Batch Image Convert",
        shortLabel: "Images",
        groupId: "media-visual",
        groupIndex: "04",
        groupLabel: "Media & Visual",
        description: "Parallel WebP/PNG/JPEG conversion, Lanczos3 resize, and automatic EXIF strip.",
        keywords: ["image", "webp", "png", "jpeg", "resize", "exif", "batch"],
      },
      {
        id: "images/vectorize",
        code: "4-2",
        label: "Enhance & Vectorize",
        shortLabel: "Vectorize",
        groupId: "media-visual",
        groupIndex: "04",
        groupLabel: "Media & Visual",
        description: "Preprocess, fade-extract, Real-ESRGAN HD upscale, and trace color-layered SVG.",
        keywords: ["svg", "vectorize", "vtracer", "upscale", "realesrgan", "crop", "fade"],
      },
      {
        id: "images/pixel-code",
        code: "4-3",
        label: "Pixel-to-Code",
        shortLabel: "Pixel Code",
        groupId: "media-visual",
        groupIndex: "04",
        groupLabel: "Media & Visual",
        description: "Export pixel art into RLE SVG rects, CSS box-shadow, C OLED/RGB565, or Rust arrays.",
        keywords: ["pixel", "sprite", "oled", "rgb565", "box-shadow", "embedded"],
      },
      {
        id: "qr/generate",
        code: "4-4",
        label: "QR Generator",
        shortLabel: "QR Gen",
        groupId: "media-visual",
        groupIndex: "04",
        groupLabel: "Media & Visual",
        description: "Generate pure-Rust SVG and PNG QR codes with custom colors and error correction.",
        keywords: ["qr", "qrcode", "generate", "svg", "png"],
      },
      {
        id: "qr/scan",
        code: "4-5",
        label: "QR Scanner",
        shortLabel: "QR Scan",
        groupId: "media-visual",
        groupIndex: "04",
        groupLabel: "Media & Visual",
        description: "Decode QR payloads from uploaded PNG, JPEG, or WebP images locally.",
        keywords: ["qr", "scan", "decode", "barcode"],
      },
      {
        id: "media/youtube",
        code: "4-6",
        label: "YouTube Downloader",
        shortLabel: "YouTube",
        groupId: "media-visual",
        groupIndex: "04",
        groupLabel: "Media & Visual",
        description: "Download MP4 video or MP3 audio via yt-dlp and ffmpeg with live job progress.",
        keywords: ["youtube", "yt-dlp", "mp4", "mp3", "video", "audio", "download"],
      },
      {
        id: "media/ffmpeg",
        code: "4-7",
        label: "FFmpeg Studio",
        shortLabel: "FFmpeg",
        groupId: "media-visual",
        groupIndex: "04",
        groupLabel: "Media & Visual",
        description: "Trim video, extract audio, two-pass target compress, GIF render, and PNG sequences.",
        keywords: ["ffmpeg", "trim", "compress", "gif", "audio", "video", "sequence"],
      },
    ],
  },
  {
    id: "docs-files",
    index: "05",
    label: "Docs & Files",
    items: [
      {
        id: "docs/pdf-docx",
        code: "5-1",
        label: "PDF <-> DOCX",
        shortLabel: "PDF/DOCX",
        groupId: "docs-files",
        groupIndex: "05",
        groupLabel: "Docs & Files",
        description: "Convert between PDF and DOCX using headless LibreOffice or AI structure mode.",
        keywords: ["pdf", "docx", "word", "libreoffice", "soffice", "convert"],
      },
      {
        id: "docs/md-pdf",
        code: "5-2",
        label: "Markdown -> PDF",
        shortLabel: "MD to PDF",
        groupId: "docs-files",
        groupIndex: "05",
        groupLabel: "Docs & Files",
        description: "Compile Markdown into styled Typst or Pandoc PDF reports with live preview.",
        keywords: ["markdown", "pdf", "typst", "pandoc", "report", "cv"],
      },
      {
        id: "docs/markitdown",
        code: "5-3",
        label: "Docs -> Markdown",
        shortLabel: "MarkItDown",
        groupId: "docs-files",
        groupIndex: "05",
        groupLabel: "Docs & Files",
        description: "Batch convert HTML, Excel, DOCX, and PDF to Markdown via Rust or Python engine.",
        keywords: ["markitdown", "markdown", "excel", "docx", "html", "batch"],
      },
      {
        id: "docs/pdf-utils",
        code: "5-4",
        label: "PDF Utilities",
        shortLabel: "PDF Tools",
        groupId: "docs-files",
        groupIndex: "05",
        groupLabel: "Docs & Files",
        description: "Visual page organizer, merge, split, rotate, watermark, and structural PDF compress.",
        keywords: ["pdf", "merge", "split", "rotate", "watermark", "compress", "organize"],
      },
      {
        id: "files/duplicates",
        code: "5-5",
        label: "Duplicate Finder",
        shortLabel: "Duplicates",
        groupId: "docs-files",
        groupIndex: "05",
        groupLabel: "Docs & Files",
        description: "Find exact duplicate files using parallel BLAKE3 hashing with Recycle Bin safety.",
        keywords: ["duplicate", "files", "blake3", "cleanup", "trash"],
      },
      {
        id: "files/rename",
        code: "5-6",
        label: "Batch Rename",
        shortLabel: "Rename",
        groupId: "docs-files",
        groupIndex: "05",
        groupLabel: "Docs & Files",
        description: "Preview collision-checked two-phase folder renames with one-click undo log.",
        keywords: ["rename", "batch", "files", "regex", "undo"],
      },
      {
        id: "files/disk",
        code: "5-7",
        label: "Disk Usage",
        shortLabel: "Disk Usage",
        groupId: "docs-files",
        groupIndex: "05",
        groupLabel: "Docs & Files",
        description: "Inspect directory sizes and surface heavy node_modules or target build caches.",
        keywords: ["disk", "storage", "space", "folder", "size", "cache"],
      },
    ],
  },
  {
    id: "system-spec",
    index: "06",
    label: "System & Spec",
    items: [
      {
        id: "network/ports",
        code: "6-1",
        label: "Port Inspector",
        shortLabel: "Ports",
        groupId: "system-spec",
        groupIndex: "06",
        groupLabel: "System & Spec",
        description: "Inspect active local TCP/UDP listeners and terminate safe user processes.",
        keywords: ["port", "tcp", "udp", "process", "pid", "kill", "network"],
      },
      {
        id: "network/lan-drop",
        code: "6-2",
        label: "LAN Drop",
        shortLabel: "LAN Drop",
        groupId: "system-spec",
        groupIndex: "06",
        groupLabel: "System & Spec",
        description: "Transfer files between laptop and phone over LAN via ephemeral QR token.",
        keywords: ["lan", "drop", "transfer", "phone", "wifi", "share"],
      },
      {
        id: "specialist/evm",
        code: "6-3",
        label: "EVM Toolkit",
        shortLabel: "EVM",
        groupId: "system-spec",
        groupIndex: "06",
        groupLabel: "System & Spec",
        description: "Exact u128 Wei/Gwei/Ether conversion, EIP-55 checksum, Keccak-256, and ABI decode.",
        keywords: ["evm", "ethereum", "wei", "gwei", "keccak", "abi", "calldata", "web3"],
      },
      {
        id: "specialist/glb",
        code: "6-4",
        label: "GLB 3D Inspector",
        shortLabel: "GLB 3D",
        groupId: "system-spec",
        groupIndex: "06",
        groupLabel: "System & Spec",
        description: "Inspect binary glTF 2.0 scenes, meshes, materials, and texture budgets in Rust.",
        keywords: ["glb", "gltf", "3d", "mesh", "blender", "threejs"],
      },
      {
        id: "specialist/ocr",
        code: "6-5",
        label: "Local OCR",
        shortLabel: "OCR",
        groupId: "system-spec",
        groupIndex: "06",
        groupLabel: "System & Spec",
        description: "Extract text from PNG, JPEG, or WebP screenshots using local Tesseract CLI.",
        keywords: ["ocr", "tesseract", "text", "image", "scan"],
      },
      {
        id: "specialist/markdown-qa",
        code: "6-6",
        label: "Markdown Q&A",
        shortLabel: "MD Q&A",
        groupId: "system-spec",
        groupIndex: "06",
        groupLabel: "System & Spec",
        description: "Summarize, extract action items, or query Markdown notes using your opt-in AI.",
        keywords: ["markdown", "qa", "summary", "ai", "notes"],
      },
      {
        id: "ai",
        code: "6-7",
        label: "AI Settings",
        shortLabel: "AI",
        groupId: "system-spec",
        groupIndex: "06",
        groupLabel: "System & Spec",
        description: "Configure opt-in OpenAI-compatible APIs or headless agy CLI with keyring storage.",
        keywords: ["ai", "llm", "gemini", "openrouter", "ollama", "agy", "keyring"],
      },
      {
        id: "system",
        code: "6-8",
        label: "System & Tools",
        shortLabel: "System",
        groupId: "system-spec",
        groupIndex: "06",
        groupLabel: "System & Spec",
        description: "Check CLI binary availability, custom binary paths, upload limits, and temp cleanup.",
        keywords: ["system", "cli", "temp", "preferences", "limits", "health"],
      },
    ],
  },
];

export const ALL_NAV_TOOLS: NavToolEntry[] = NAV_GROUPS.flatMap((g) => g.items);

export const STYLEGUIDE_ENTRY: NavToolEntry = {
  id: "styleguide",
  code: "0-0",
  label: "Design Styleguide",
  shortLabel: "Styleguide",
  groupId: "design",
  groupIndex: "00",
  groupLabel: "Design System",
  description: "Live Cobalt Blueprint tokens, typography, and interactive UI primitives.",
  keywords: ["styleguide", "design", "tokens", "colors", "blueprint", "ui", "components"],
};

const ROUTE_SET = new Set<string>([
  ...ALL_NAV_TOOLS.map((t) => t.id),
  STYLEGUIDE_ENTRY.id,
]);

const LEGACY_HASH_ALIAS: Record<string, ToolRouteId> = {
  crypto: "crypto/hash",
  auth: "auth/jwt",
  text: "text/structured",
  qr: "qr/generate",
  images: "images/batch",
  media: "media/youtube",
  docs: "docs/pdf-docx",
  files: "files/duplicates",
  specialist: "specialist/evm",
  network: "network/ports",
};

export function parseToolRouteFromLocation(): ToolRouteId {
  if (typeof window === "undefined") return "inbox";
  const pathname = window.location.pathname.replace(/\/+$/, "").toLowerCase();
  if (pathname === "/styleguide") return "styleguide";

  const rawHash = window.location.hash.replace(/^#\/?/, "").toLowerCase();
  if (!rawHash) return "inbox";
  if (ROUTE_SET.has(rawHash)) return rawHash as ToolRouteId;
  if (rawHash in LEGACY_HASH_ALIAS) return LEGACY_HASH_ALIAS[rawHash];
  return "inbox";
}

export function findNavEntry(route: ToolRouteId): NavToolEntry {
  if (route === "styleguide") return STYLEGUIDE_ENTRY;
  return ALL_NAV_TOOLS.find((t) => t.id === route) ?? ALL_NAV_TOOLS[0];
}
