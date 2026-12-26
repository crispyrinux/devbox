export type ItemCategory = "repo" | "skill" | "tool" | "article" | "video";
export type ItemStatus = "inbox" | "trying" | "useful" | "archived";
export type EnrichmentStatus = "none" | "ok" | "failed";

export interface DiscoveryItem {
  id: string;
  url: string;
  title: string;
  category: ItemCategory;
  status: ItemStatus;
  source_host: string;
  github_owner: string | null;
  github_repo: string | null;
  description: string;
  language: string | null;
  stars: number | null;
  tags: string[];
  notes: string;
  enrichment_status: EnrichmentStatus;
  created_at: string;
  updated_at: string;
}

export interface InboxCounts {
  all: number;
  inbox: number;
  trying: number;
  useful: number;
  archived: number;
}

export interface InboxListResponse {
  items: DiscoveryItem[];
  counts: InboxCounts;
}

export interface CreateItemPayload {
  url: string;
  title?: string;
  category?: ItemCategory;
  tags?: string[];
  notes?: string;
  auto_enrich?: boolean;
}

export interface UpdateItemPayload {
  url?: string;
  title?: string;
  category?: ItemCategory;
  status?: ItemStatus;
  tags?: string[];
  notes?: string;
}

export interface InboxMediaCapabilities {
  yt_dlp_available: boolean;
  yt_dlp_version: string | null;
  ai_backend: AiBackendKind;
  install_hint: string;
}

export interface ExtractMediaPayload {
  url?: string;
  manual_caption?: string;
  use_ai?: boolean;
}

export interface ExtractedCandidate {
  name: string;
  category: ItemCategory;
  suggested_url: string | null;
  tags: string[];
  source: string;
  reason: string;
}

export interface ExtractMediaResponse {
  platform: string;
  source_url: string | null;
  uploader: string | null;
  media_title: string | null;
  raw_caption: string;
  candidates: ExtractedCandidate[];
  ai_used: boolean;
  ai_backend: string;
  ai_warning: string | null;
}

export type HashAlgorithm = "md5" | "sha256" | "sha512" | "blake3";

export interface HashTextPayload {
  input: string;
  algorithms: HashAlgorithm[];
  hmac_key?: string;
}

export interface HashDigest {
  algorithm: HashAlgorithm;
  hex: string;
  base64: string;
}

export interface HashResponse {
  mode: "digest" | "hmac";
  byte_len: number;
  elapsed_us: number;
  filename: string | null;
  results: HashDigest[];
}

export type CodecKind = "base64" | "base64url" | "hex" | "url";
export type TransformMode = "encode" | "decode";

export interface EncodePayload {
  mode: TransformMode;
  codec: CodecKind;
  input: string;
}

export interface EncodeResponse {
  output: string;
  input_bytes: number;
  output_bytes: number;
}

export type IdKind = "uuid_v4" | "uuid_v7" | "ulid" | "nano_id";

export interface GenerateIdsPayload {
  kind: IdKind;
  count: number;
  length?: number;
}

export interface GenerateIdsResponse {
  kind: IdKind;
  count: number;
  ids: string[];
}

export interface JwtInspectPayload {
  token: string;
  secret_or_pem?: string;
  algorithm?: string;
}

export interface JwtTimingInfo {
  iat: string | null;
  nbf: string | null;
  exp: string | null;
  status: "active" | "expired" | "not_yet_valid" | "no_expiry";
  expires_in_secs: number | null;
}

export interface JwtInspectResponse {
  algorithm: string;
  header: Record<string, unknown>;
  claims: Record<string, unknown>;
  timing: JwtTimingInfo;
  verification_status: "unverified" | "valid" | "invalid";
  verification_detail: string;
}

export type PasswordAlgorithm = "bcrypt" | "argon2id";

export interface PasswordHashPayload {
  algorithm: PasswordAlgorithm;
  password: string;
  bcrypt_cost?: number;
}

export interface PasswordHashResponse {
  algorithm: PasswordAlgorithm;
  hash: string;
  elapsed_ms: number;
}

export interface PasswordVerifyPayload {
  password: string;
  hash: string;
}

export interface PasswordVerifyResponse {
  matched: boolean;
  detected_algorithm: "bcrypt" | "argon2";
  elapsed_ms: number;
}

export type QrFormat = "svg" | "png";
export type QrEccLevel = "L" | "M" | "Q" | "H";

export interface QrGeneratePayload {
  text: string;
  format: QrFormat;
  size_px: number;
  ecc: QrEccLevel;
  fg_hex: string;
  bg_hex: string;
  margin: number;
}

export interface QrScanResponse {
  filename: string;
  detected_mime: string;
  byte_len: number;
  results: string[];
}

export type StructuredFormat = "json" | "yaml" | "toml";

export interface StructuredPayload {
  input: string;
  input_format: StructuredFormat;
  output_format: StructuredFormat;
  indent?: number;
  minify?: boolean;
}

export interface StructuredResponse {
  output: string;
  valid: boolean;
  input_bytes: number;
  output_bytes: number;
}

export interface JqPayload {
  json_input: string;
  query: string;
}

export interface JqResponse {
  results: unknown[];
  count: number;
  formatted: string;
}

export interface SqlFormatPayload {
  sql: string;
  indent?: number;
  uppercase?: boolean;
}

export interface SqlFormatResponse {
  formatted: string;
  line_count: number;
}

export interface RegexTestPayload {
  pattern: string;
  text: string;
  case_insensitive?: boolean;
  multiline?: boolean;
  dot_matches_new_line?: boolean;
  replace_with?: string;
}

export interface RegexMatchItem {
  start: number;
  end: number;
  text: string;
  groups: Array<string | null>;
}

export interface RegexTestResponse {
  match_count: number;
  truncated: boolean;
  matches: RegexMatchItem[];
  replaced: string | null;
}

export type DiffMode = "lines" | "words";

export interface DiffPayload {
  left: string;
  right: string;
  mode?: DiffMode;
  ignore_whitespace?: boolean;
}

export interface DiffChunk {
  tag: "equal" | "delete" | "insert";
  old_index: number | null;
  new_index: number | null;
  value: string;
}

export interface DiffResponse {
  added: number;
  removed: number;
  unchanged: number;
  chunks: DiffChunk[];
}

export interface TimeConvertPayload {
  input?: string;
  timezone?: string;
}

export interface TimeConvertResponse {
  unix_seconds: number;
  unix_millis: number;
  utc_rfc3339: string;
  timezone: string;
  local_formatted: string;
  relative: string;
}

export interface CronExplainPayload {
  expression: string;
  timezone?: string;
  count?: number;
}

export interface CronOccurrence {
  local: string;
  utc: string;
}

export interface CronExplainResponse {
  expression: string;
  timezone: string;
  description: string;
  next_runs: CronOccurrence[];
}

export interface CliProbeResult {
  name: string;
  binary: string;
  role: string;
  available: boolean;
  version: string | null;
  custom_path: string | null;
  resolved_path: string;
  source: "override" | "env" | "path";
}

export interface TempStats {
  root_dir: string;
  entry_count: number;
  total_bytes: number;
}

export interface CleanupReport {
  removed_entries: number;
  freed_bytes: number;
}

export interface AppPreferences {
  max_pdf_upload_mb: number;
  max_pdf_merge_files: number;
  max_image_upload_mb: number;
  max_image_batch_files: number;
  image_parallel_chunk: number;
  hard_max_upload_mb: number;
}

export interface SystemStatusResponse {
  bind: string;
  cli_tools: CliProbeResult[];
  temp: TempStats;
  inbox_count: number;
  active_jobs_count: number;
  preferences: AppPreferences;
}

export interface ToolMeta {
  id: string;
  name: string;
  category: string;
  status: "active" | "planned";
  summary: string;
  route: string | null;
}

export type OutputImageFormat = "webp" | "png" | "jpg" | "keep";

export interface ProcessedImageItem {
  original_name: string;
  output_name: string;
  original_bytes: number;
  output_bytes: number;
  original_width: number;
  original_height: number;
  output_width: number;
  output_height: number;
  output_format: string;
  exif_stripped: boolean;
}

export interface BatchImagesResponse {
  batch_id: string;
  download_url: string;
  download_filename: string;
  download_mime: string;
  is_zip: boolean;
  file_count: number;
  total_original_bytes: number;
  total_output_bytes: number;
  items: ProcessedImageItem[];
}

export interface PortEntry {
  protocol: string;
  local_addr: string;
  port: number;
  state: string;
  pid: number;
  process_name: string;
  exe_path: string | null;
  is_protected: boolean;
}

export interface KillProcessResponse {
  pid: number;
  process_name: string;
  killed: boolean;
}

export type LanDropBindMode = "lan" | "loopback";
export type DropFileOrigin = "pc" | "phone";

export interface SharedDropFile {
  id: string;
  filename: string;
  size_bytes: number;
  content_type: string;
  origin: DropFileOrigin;
  uploaded_at: string;
}

export interface LanDropSessionInfo {
  session_id: string;
  url: string;
  host_ip: string;
  port: number;
  bind_mode: LanDropBindMode;
  expires_at: string;
  ttl_minutes: number;
  qr_svg: string;
  files: SharedDropFile[];
}

export interface LanDropStatus {
  active: boolean;
  detected_lan_ip: string | null;
  session: LanDropSessionInfo | null;
}

export interface StartLanDropPayload {
  ttl_minutes?: number;
  bind_mode?: LanDropBindMode;
}

export type JobStatus =
  | "queued"
  | "running"
  | "completed"
  | "failed"
  | "cancelled";

export interface JobRecord {
  id: string;
  kind: string;
  title: string;
  status: JobStatus;
  progress_pct: number;
  stage_message: string;
  input_summary: Record<string, unknown>;
  has_output: boolean;
  output_filename: string | null;
  output_mime: string | null;
  error_message: string | null;
  created_at: string;
  updated_at: string;
}

export interface CreateDemoJobPayload {
  steps?: number;
  step_delay_ms?: number;
  should_fail?: boolean;
}

export interface ClearJobsHistoryResponse {
  removed: number;
}

export type AiBackendKind = "none" | "openai_compat" | "agy_cli";
export type AiProviderPreset = "gemini" | "openrouter" | "ollama" | "custom";

export interface AiSettingsResponse {
  active_backend: AiBackendKind;
  provider_preset: AiProviderPreset;
  base_url: string;
  model: string;
  has_key: boolean;
  key_preview: string | null;
  agy_available: boolean;
  updated_at: string;
}

export interface UpdateAiSettingsPayload {
  active_backend: AiBackendKind;
  provider_preset?: AiProviderPreset;
  base_url?: string;
  model?: string;
  api_key?: string;
}

export interface AiTestPayload {
  prompt?: string;
}

export interface AiTestResponse {
  ok: boolean;
  provider: string;
  model: string;
  reply: string;
  latency_ms: number;
}

export interface MediaCapabilities {
  yt_dlp_available: boolean;
  yt_dlp_version: string | null;
  ffmpeg_available: boolean;
  ffmpeg_version: string | null;
  ffprobe_available: boolean;
  install_hint: string;
}

export type YoutubeDownloadMode =
  | "mp4_best"
  | "mp4_1080"
  | "mp4_720"
  | "mp3_audio";

export interface YoutubeInfoPayload {
  url: string;
}

export interface YoutubeVideoInfo {
  id: string;
  title: string;
  uploader: string | null;
  duration_secs: number | null;
  thumbnail_url: string | null;
  webpage_url: string;
}

export interface YoutubeDownloadPayload {
  url: string;
  mode: YoutubeDownloadMode;
  title_hint?: string;
}

export type FfmpegAudioFormat = "mp3" | "wav" | "m4a";

export type FfmpegOperation =
  | "trim"
  | "extract-audio"
  | "compress"
  | "to-gif"
  | "sequence-to-mp4";

export interface DocsCapabilities {
  soffice_available: boolean;
  soffice_version: string | null;
  pandoc_available: boolean;
  pandoc_version: string | null;
  typst_available: boolean;
  typst_version: string | null;
  markitdown_python_available: boolean;
  markitdown_python_version: string | null;
  ai_backend: AiBackendKind;
  install_hint: string;
}

export type MarkitdownEngine = "rust" | "python";

export type PdfConvertMode = "layout" | "ai_structure";
export type AiStructureOutput = "docx" | "markdown";

export interface PageValidationItem {
  page: number;
  source_tokens: number;
  output_tokens: number;
  recall_pct: number;
  jaccard_pct: number;
  high_deviation: boolean;
}

export interface StructureValidationReport {
  total_pages: number;
  flagged_pages: number;
  avg_recall_pct: number;
  provider: string;
  model: string;
  pages: PageValidationItem[];
}

export type MdPdfTemplate = "clean-report" | "academic" | "minimal-cv";
export type MdPdfEngine = "typst" | "pandoc";

export interface MdToPdfPayload {
  markdown: string;
  title?: string;
  author?: string;
  template: MdPdfTemplate;
  engine: MdPdfEngine;
}

export interface MdToPdfPreviewResponse {
  typst_source: string;
  template: MdPdfTemplate;
  engine: MdPdfEngine;
  suggested_filename: string;
  byte_length: number;
}

export interface MarkitdownItemResponse {
  filename: string;
  format: string | null;
  ok: boolean;
  markdown_preview: string;
  truncated_preview: boolean;
  char_count: number;
  low_text_pdf: boolean;
  ai_refined: boolean;
  warnings: string[];
  error: string | null;
}

export interface MarkitdownBatchResponse {
  batch_id: string;
  total: number;
  succeeded: number;
  failed: number;
  duration_ms: number;
  is_zip: boolean;
  download_filename: string | null;
  download_url: string | null;
  ai_warning: string | null;
  items: MarkitdownItemResponse[];
}

export type WatermarkPosition = "center" | "top" | "bottom";

export interface PdfPageInfo {
  page: number;
  width_pt: number;
  height_pt: number;
  rotation: number;
}

export interface PdfInspectResponse {
  filename: string;
  version: string;
  file_bytes: number;
  page_count: number;
  title: string | null;
  author: string | null;
  creator: string | null;
  pages: PdfPageInfo[];
}

export interface OrganizePageSpec {
  page: number;
  rotate: number;
}

export interface PdfToolResponse {
  operation: string;
  id: string;
  input_bytes: number;
  output_bytes: number;
  saved_pct: number | null;
  page_count: number;
  download_filename: string;
  download_url: string;
  inline_preview_url: string;
}

export interface DuplicateGroup {
  blake3_hex: string;
  size_bytes: number;
  reclaimable_bytes: number;
  paths: string[];
}

export interface DuplicateScanResponse {
  root_dir: string;
  scanned_files: number;
  size_candidates: number;
  prefix_candidates: number;
  duplicate_groups: number;
  total_reclaimable_bytes: number;
  truncated: boolean;
  duration_ms: number;
  groups: DuplicateGroup[];
}

export interface TrashFilesResponse {
  root_dir: string;
  trashed_count: number;
  trashed_paths: string[];
}

export interface RenamePair {
  from: string;
  to: string;
}

export interface RenamePreviewItem {
  from: string;
  to: string;
  original_name: string;
  new_name: string;
  changed: boolean;
  collision: boolean;
  invalid_reason: string | null;
}

export interface RenamePreviewResponse {
  root_dir: string;
  total_scanned: number;
  changed_count: number;
  collision_count: number;
  invalid_count: number;
  items: RenamePreviewItem[];
}

export interface RenameApplyResponse {
  undo_id: string;
  root_dir: string;
  renamed_count: number;
}

export interface RenameUndoResponse {
  undo_id: string;
  restored_count: number;
}

export interface UndoBatchSummary {
  undo_id: string;
  root_dir: string;
  created_at: string;
  file_count: number;
}

export interface DiskEntryItem {
  name: string;
  path: string;
  is_dir: boolean;
  size_bytes: number;
  file_count: number;
  percent_of_total: number;
  is_heavy_cache: boolean;
}

export interface DiskUsageResponse {
  root_dir: string;
  total_bytes: number;
  total_files: number;
  total_dirs: number;
  duration_ms: number;
  entries: DiskEntryItem[];
  heavy_caches: DiskEntryItem[];
}

export type CertKeyType = "ecdsa_p256" | "ed25519" | "rsa_2048";
export type KeypairAlgorithm =
  | "ed25519"
  | "x25519"
  | "ecdsa_p256"
  | "rsa_2048"
  | "rsa_4096";

export interface InspectedCertificate {
  index: number;
  version: string;
  subject: string;
  issuer: string;
  serial_hex: string;
  signature_algorithm: string;
  public_key_algorithm: string;
  public_key_bits: number | null;
  not_before: string;
  not_after: string;
  is_expired: boolean;
  days_remaining: number;
  is_ca: boolean;
  san_dns: string[];
  san_ips: string[];
  san_uris: string[];
  san_emails: string[];
  sha256_fingerprint: string;
  blake3_fingerprint: string;
}

export interface InspectCertResponse {
  count: number;
  certificates: InspectedCertificate[];
}

export interface SelfSignedCertResponse {
  certificate_pem: string;
  private_key_pem: string;
  key_type: string;
  inspected: InspectedCertificate;
  ephemeral_notice: string;
}

export interface GenerateKeypairResponse {
  algorithm: string;
  key_bits: number;
  private_key_pem: string;
  public_key_pem: string;
  public_jwk: Record<string, unknown>;
  private_jwk: Record<string, unknown>;
  fingerprint_sha256: string;
  ephemeral_notice: string;
}

export type EvmUnit = "wei" | "gwei" | "ether";

export interface EvmUnitsResponse {
  wei: string;
  gwei: string;
  ether: string;
  wei_hex: string;
}

export interface EvmAddressResponse {
  input: string;
  checksummed: string;
  lowercase: string;
  input_matches_checksum: boolean;
}

export interface EvmKeccakResponse {
  keccak256: string;
  selector_4byte: string;
  byte_length: number;
}

export interface CalldataWord {
  index: number;
  byte_offset: number;
  raw_hex: string;
  as_address: string | null;
  as_uint_dec: string | null;
  ascii_hint: string | null;
}

export interface EvmCalldataResponse {
  selector: string;
  signature_matches: boolean | null;
  expected_selector: string | null;
  payload_bytes: number;
  word_count: number;
  trailing_hex: string | null;
  words: CalldataWord[];
}

export interface GlbInspectResponse {
  filename: string;
  file_bytes: number;
  gltf_version: number;
  generator: string | null;
  scene_count: number;
  node_count: number;
  mesh_count: number;
  primitive_count: number;
  total_vertices: number;
  total_triangles: number;
  material_count: number;
  material_names: string[];
  texture_count: number;
  image_count: number;
  embedded_image_bytes: number;
  animation_count: number;
  animation_names: string[];
  bin_chunk_bytes: number;
  extensions_used: string[];
  extensions_required: string[];
  bounds_min: [number, number, number] | null;
  bounds_max: [number, number, number] | null;
}

export interface SpecialistCapabilities {
  tesseract_available: boolean;
  tesseract_version: string | null;
  gltf_transform_available: boolean;
  ai_backend: string;
  tesseract_install_hint: string;
}

export interface OcrResultResponse {
  filename: string;
  lang: string;
  text: string;
  char_count: number;
  word_count: number;
  duration_ms: number;
}

export type MarkdownQaMode = "summarize" | "qa" | "extract_actions";

export interface MarkdownDocStats {
  heading_count: number;
  word_count: number;
  char_count: number;
  code_block_count: number;
  outline: string[];
}

export interface MarkdownQaResponse {
  mode: MarkdownQaMode;
  stats: MarkdownDocStats;
  answer: string;
  provider: string;
  model: string;
  latency_ms: number;
}

export interface ImageCapabilities {
  preprocess_available?: boolean;
  vtracer_available: boolean;
  realesrgan_available: boolean;
  realesrgan_version: string | null;
  realesrgan_models: string[];
  realesrgan_install_hint: string;
  ai_backend: string;
}

export type KnockoutMode = "none" | "auto_corners" | "pick_color" | "soft_alpha";

export interface CropRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface PaletteSwatch {
  hex: string;
  percent: number;
}

export interface PreprocessResponse {
  id: string;
  filename: string;
  source_width: number;
  source_height: number;
  output_width: number;
  output_height: number;
  knockout_mode: KnockoutMode;
  removed_bg_pixels: number;
  soft_alpha_pixels: number;
  detected_bg_hex: string | null;
  fade_ink_hex: string | null;
  smooth_radius: number;
  quantize_colors: number | null;
  remapped_pixels: number;
  palette: PaletteSwatch[];
  byte_size: number;
  duration_ms: number;
  download_filename: string;
  preview_url: string;
  download_url: string;
}

export type UpscaleModel =
  | "realesrgan-x4plus-anime"
  | "realesrgan-x4plus"
  | "realesr-animevideov3";

export type VectorizePreset = "logo" | "poster" | "binary" | "photo";

export interface VectorizeResponse {
  id: string;
  filename: string;
  preset: string;
  source_width: number;
  source_height: number;
  traced_width: number;
  traced_height: number;
  path_count: number;
  grouped_by_color: boolean;
  color_groups: number;
  byte_size: number;
  duration_ms: number;
  svg: string;
  download_filename: string;
  download_url: string;
}

export type PixelCodeFormat =
  | "svg_rect_rle"
  | "css_box_shadow"
  | "c_oled_1bit"
  | "c_rgb565"
  | "rust_rgba"
  | "data_uri";

export type PixelResizeFilter = "nearest" | "lanczos3";

export interface PixelCodeResponse {
  filename: string;
  format: string;
  language: string;
  source_width: number;
  source_height: number;
  output_width: number;
  output_height: number;
  element_count: number;
  byte_size: number;
  code: string;
}

export type SvgRefineMode = "cleanup" | "react_tsx" | "custom";

export interface RefineSvgResponse {
  mode: SvgRefineMode;
  output: string;
  output_bytes: number;
  provider: string;
  model: string;
  latency_ms: number;
}

export type LogLevel = "trace" | "debug" | "info" | "warn" | "error";

export interface LogEntry {
  seq: number;
  timestamp: string;
  level: LogLevel;
  target: string;
  message: string;
  fields: string | null;
}

export interface LogCounts {
  total: number;
  info: number;
  warn: number;
  error: number;
}

export interface LogsResponse {
  entries: LogEntry[];
  counts: LogCounts;
}

export interface ClearLogsResponse {
  cleared: number;
}
