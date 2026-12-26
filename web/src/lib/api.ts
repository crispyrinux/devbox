import type {
  AiSettingsResponse,
  AiStructureOutput,
  AiTestPayload,
  AiTestResponse,
  AppPreferences,
  BatchImagesResponse,
  CertKeyType,
  CleanupReport,
  CliProbeResult,
  ClearJobsHistoryResponse,
  ClearLogsResponse,
  CreateDemoJobPayload,
  CreateItemPayload,
  DiscoveryItem,
  DiskUsageResponse,
  DocsCapabilities,
  DuplicateScanResponse,
  EncodePayload,
  EncodeResponse,
  EvmAddressResponse,
  EvmCalldataResponse,
  EvmKeccakResponse,
  EvmUnit,
  EvmUnitsResponse,
  ExtractMediaPayload,
  ExtractMediaResponse,
  FfmpegAudioFormat,
  GenerateIdsPayload,
  GenerateIdsResponse,
  GenerateKeypairResponse,
  GlbInspectResponse,
  HashAlgorithm,
  HashResponse,
  HashTextPayload,
  ImageCapabilities,
  KnockoutMode,
  CropRect,
  PreprocessResponse,
  InboxListResponse,
  InboxMediaCapabilities,
  InspectCertResponse,
  ItemCategory,
  ItemStatus,
  JobRecord,
  JwtInspectPayload,
  JwtInspectResponse,
  KeypairAlgorithm,
  KillProcessResponse,
  LanDropStatus,
  LogsResponse,
  MarkitdownBatchResponse,
  MarkitdownEngine,
  MarkdownQaMode,
  MarkdownQaResponse,
  MdToPdfPayload,
  MdToPdfPreviewResponse,
  MediaCapabilities,
  OcrResultResponse,
  OrganizePageSpec,
  OutputImageFormat,
  PasswordHashPayload,
  PasswordHashResponse,
  PasswordVerifyPayload,
  PasswordVerifyResponse,
  PdfConvertMode,
  PdfInspectResponse,
  PdfToolResponse,
  PixelCodeFormat,
  PixelCodeResponse,
  PixelResizeFilter,
  PortEntry,
  QrFormat,
  QrGeneratePayload,
  QrScanResponse,
  RefineSvgResponse,
  RegexTestPayload,
  RegexTestResponse,
  RenameApplyResponse,
  RenamePair,
  RenamePreviewResponse,
  RenameUndoResponse,
  SelfSignedCertResponse,
  SharedDropFile,
  SpecialistCapabilities,
  SqlFormatPayload,
  SqlFormatResponse,
  StartLanDropPayload,
  StructureValidationReport,
  StructuredPayload,
  StructuredResponse,
  SvgRefineMode,
  SystemStatusResponse,
  TimeConvertPayload,
  TimeConvertResponse,
  CronExplainPayload,
  CronExplainResponse,
  DiffPayload,
  DiffResponse,
  JqPayload,
  JqResponse,
  ToolMeta,
  TrashFilesResponse,
  UndoBatchSummary,
  UpdateAiSettingsPayload,
  UpdateItemPayload,
  UpscaleModel,
  VectorizePreset,
  VectorizeResponse,
  WatermarkPosition,
  YoutubeDownloadPayload,
  YoutubeInfoPayload,
  YoutubeVideoInfo,
} from "./types";

interface ApiErrorPayload {
  error?: {
    code?: string;
    message?: string;
  };
}

async function parseResponse<T>(response: Response): Promise<T> {
  if (response.status === 204) {
    return undefined as T;
  }

  const text = await response.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = null;
    }
  }

  if (!response.ok) {
    const errPayload = parsed as ApiErrorPayload | null;
    const message =
      errPayload?.error?.message ??
      `Request failed with HTTP ${response.status}`;
    throw new Error(message);
  }

  return parsed as T;
}

async function requestJson<T>(url: string, init?: RequestInit): Promise<T> {
  const response = await fetch(url, {
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {}),
    },
    ...init,
  });

  return parseResponse<T>(response);
}

export interface InboxFilterParams {
  q?: string;
  status?: ItemStatus | "all";
  category?: ItemCategory | "all";
  tag?: string;
}

export function listInboxItems(params: InboxFilterParams): Promise<InboxListResponse> {
  const query = new URLSearchParams();
  if (params.q && params.q.trim()) {
    query.set("q", params.q.trim());
  }
  if (params.status && params.status !== "all") {
    query.set("status", params.status);
  }
  if (params.category && params.category !== "all") {
    query.set("category", params.category);
  }
  if (params.tag && params.tag.trim()) {
    query.set("tag", params.tag.trim());
  }
  const suffix = query.toString() ? `?${query.toString()}` : "";
  return requestJson<InboxListResponse>(`/api/tools/inbox${suffix}`);
}

export function createInboxItem(payload: CreateItemPayload): Promise<DiscoveryItem> {
  return requestJson<DiscoveryItem>("/api/tools/inbox", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function updateInboxItem(
  id: string,
  payload: UpdateItemPayload
): Promise<DiscoveryItem> {
  return requestJson<DiscoveryItem>(`/api/tools/inbox/${encodeURIComponent(id)}`, {
    method: "PATCH",
    body: JSON.stringify(payload),
  });
}

export function enrichInboxItem(id: string): Promise<DiscoveryItem> {
  return requestJson<DiscoveryItem>(
    `/api/tools/inbox/${encodeURIComponent(id)}/enrich`,
    { method: "POST" }
  );
}

export function deleteInboxItem(id: string): Promise<void> {
  return requestJson<void>(`/api/tools/inbox/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });
}

export function fetchInboxMediaCapabilities(): Promise<InboxMediaCapabilities> {
  return requestJson<InboxMediaCapabilities>(
    "/api/tools/inbox/media-capabilities"
  );
}

export function extractInboxMedia(
  payload: ExtractMediaPayload
): Promise<ExtractMediaResponse> {
  return requestJson<ExtractMediaResponse>("/api/tools/inbox/extract-media", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function computeTextHash(payload: HashTextPayload): Promise<HashResponse> {
  return requestJson<HashResponse>("/api/tools/crypto/hash", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export async function computeFileHash(
  file: File,
  algorithms: HashAlgorithm[]
): Promise<HashResponse> {
  const form = new FormData();
  form.append("algorithms", algorithms.join(","));
  form.append("file", file);

  // Leave Content-Type unset so the browser writes the multipart boundary automatically.
  const response = await fetch("/api/tools/crypto/hash/file", {
    method: "POST",
    body: form,
  });

  return parseResponse<HashResponse>(response);
}

export function transformEncoding(payload: EncodePayload): Promise<EncodeResponse> {
  return requestJson<EncodeResponse>("/api/tools/crypto/encode", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function generateIds(
  payload: GenerateIdsPayload
): Promise<GenerateIdsResponse> {
  return requestJson<GenerateIdsResponse>("/api/tools/crypto/ids", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function inspectJwt(
  payload: JwtInspectPayload
): Promise<JwtInspectResponse> {
  return requestJson<JwtInspectResponse>("/api/tools/auth/jwt/inspect", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function hashPassword(
  payload: PasswordHashPayload
): Promise<PasswordHashResponse> {
  return requestJson<PasswordHashResponse>("/api/tools/auth/password/hash", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function verifyPassword(
  payload: PasswordVerifyPayload
): Promise<PasswordVerifyResponse> {
  return requestJson<PasswordVerifyResponse>("/api/tools/auth/password/verify", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export interface QrGenerateResult {
  blob: Blob;
  format: QrFormat;
  svgText?: string;
}

export async function generateQrBlob(
  payload: QrGeneratePayload
): Promise<QrGenerateResult> {
  const response = await fetch("/api/tools/qr/generate", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });

  if (!response.ok) {
    const text = await response.text();
    let parsed: ApiErrorPayload | null = null;
    if (text) {
      try {
        parsed = JSON.parse(text) as ApiErrorPayload;
      } catch {
        parsed = null;
      }
    }
    throw new Error(
      parsed?.error?.message ?? `Request failed with HTTP ${response.status}`
    );
  }

  const blob = await response.blob();
  const svgText = payload.format === "svg" ? await blob.text() : undefined;
  return { blob, format: payload.format, svgText };
}

export async function scanQrImage(file: File): Promise<QrScanResponse> {
  const form = new FormData();
  form.append("file", file);

  // Leave Content-Type unset so the browser writes the multipart boundary automatically.
  const response = await fetch("/api/tools/qr/scan", {
    method: "POST",
    body: form,
  });

  return parseResponse<QrScanResponse>(response);
}

export function formatStructured(
  payload: StructuredPayload
): Promise<StructuredResponse> {
  return requestJson<StructuredResponse>("/api/tools/text/structured", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function runJqQuery(payload: JqPayload): Promise<JqResponse> {
  return requestJson<JqResponse>("/api/tools/text/jq", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function formatSql(
  payload: SqlFormatPayload
): Promise<SqlFormatResponse> {
  return requestJson<SqlFormatResponse>("/api/tools/text/sql", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function testRegex(
  payload: RegexTestPayload
): Promise<RegexTestResponse> {
  return requestJson<RegexTestResponse>("/api/tools/text/regex", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function computeDiff(payload: DiffPayload): Promise<DiffResponse> {
  return requestJson<DiffResponse>("/api/tools/text/diff", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function convertTimestamp(
  payload: TimeConvertPayload
): Promise<TimeConvertResponse> {
  return requestJson<TimeConvertResponse>("/api/tools/text/time", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function explainCron(
  payload: CronExplainPayload
): Promise<CronExplainResponse> {
  return requestJson<CronExplainResponse>("/api/tools/text/cron", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function fetchSystemStatus(): Promise<SystemStatusResponse> {
  return requestJson<SystemStatusResponse>("/api/system/status");
}

export function triggerTempCleanup(force: boolean): Promise<CleanupReport> {
  return requestJson<CleanupReport>(
    `/api/system/temp/cleanup?force=${force ? "true" : "false"}`,
    { method: "POST" }
  );
}

export function fetchToolsCatalog(): Promise<ToolMeta[]> {
  return requestJson<ToolMeta[]>("/api/tools");
}

export interface ProcessImagesOptions {
  format: OutputImageFormat;
  quality: number;
  maxWidth?: number;
  maxHeight?: number;
}

export async function processImagesBatch(
  files: File[],
  options: ProcessImagesOptions
): Promise<BatchImagesResponse> {
  const form = new FormData();
  form.append("format", options.format);
  form.append("quality", String(options.quality));
  if (typeof options.maxWidth === "number" && Number.isFinite(options.maxWidth)) {
    form.append("max_width", String(options.maxWidth));
  }
  if (typeof options.maxHeight === "number" && Number.isFinite(options.maxHeight)) {
    form.append("max_height", String(options.maxHeight));
  }
  for (const file of files) {
    form.append("files", file);
  }

  // Leave Content-Type unset so the browser writes the multipart boundary automatically.
  const response = await fetch("/api/tools/images/process", {
    method: "POST",
    body: form,
  });

  return parseResponse<BatchImagesResponse>(response);
}

export function fetchLocalPorts(params?: {
  protocol?: string;
  search?: string;
}): Promise<PortEntry[]> {
  const qs = new URLSearchParams();
  if (params?.protocol && params.protocol !== "all") {
    qs.set("protocol", params.protocol);
  }
  if (params?.search) {
    qs.set("search", params.search);
  }
  const suffix = qs.toString() ? `?${qs.toString()}` : "";
  return requestJson<PortEntry[]>(`/api/tools/network/ports${suffix}`);
}

export function killLocalProcess(pid: number): Promise<KillProcessResponse> {
  return requestJson<KillProcessResponse>(`/api/tools/network/ports/${pid}/kill`, {
    method: "POST",
  });
}

export function fetchLanDropStatus(): Promise<LanDropStatus> {
  return requestJson<LanDropStatus>("/api/tools/network/lan-drop/status");
}

export function startLanDropSession(
  payload: StartLanDropPayload
): Promise<LanDropStatus> {
  return requestJson<LanDropStatus>("/api/tools/network/lan-drop/start", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function stopLanDropSession(): Promise<LanDropStatus> {
  return requestJson<LanDropStatus>("/api/tools/network/lan-drop/stop", {
    method: "POST",
  });
}

export async function uploadLanDropFile(
  file: File
): Promise<SharedDropFile[]> {
  const form = new FormData();
  form.append("file", file);

  const response = await fetch("/api/tools/network/lan-drop/files", {
    method: "POST",
    body: form,
  });

  return parseResponse<SharedDropFile[]>(response);
}

export function deleteLanDropFile(fileId: string): Promise<void> {
  return requestJson<void>(`/api/tools/network/lan-drop/files/${fileId}`, {
    method: "DELETE",
  });
}

export function fetchJobs(params?: {
  limit?: number;
  status?: string;
}): Promise<JobRecord[]> {
  const qs = new URLSearchParams();
  if (typeof params?.limit === "number") {
    qs.set("limit", String(params.limit));
  }
  if (params?.status && params.status !== "all") {
    qs.set("status", params.status);
  }
  const suffix = qs.toString() ? `?${qs.toString()}` : "";
  return requestJson<JobRecord[]>(`/api/jobs${suffix}`);
}

export function createDemoJob(
  payload: CreateDemoJobPayload
): Promise<JobRecord> {
  return requestJson<JobRecord>("/api/jobs/demo", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function fetchJobById(id: string): Promise<JobRecord> {
  return requestJson<JobRecord>(`/api/jobs/${encodeURIComponent(id)}`);
}

export function cancelJob(id: string): Promise<JobRecord> {
  return requestJson<JobRecord>(`/api/jobs/${id}/cancel`, {
    method: "POST",
  });
}

export function clearFinishedJobs(): Promise<ClearJobsHistoryResponse> {
  return requestJson<ClearJobsHistoryResponse>("/api/jobs/history", {
    method: "DELETE",
  });
}

export function fetchAiSettings(): Promise<AiSettingsResponse> {
  return requestJson<AiSettingsResponse>("/api/settings/ai");
}

export function updateAiSettings(
  payload: UpdateAiSettingsPayload
): Promise<AiSettingsResponse> {
  return requestJson<AiSettingsResponse>("/api/settings/ai", {
    method: "PUT",
    body: JSON.stringify(payload),
  });
}

export function deleteAiApiKey(): Promise<AiSettingsResponse> {
  return requestJson<AiSettingsResponse>("/api/settings/ai/key", {
    method: "DELETE",
  });
}

export function testAiConnection(
  payload: AiTestPayload
): Promise<AiTestResponse> {
  return requestJson<AiTestResponse>("/api/settings/ai/test", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function fetchMediaCapabilities(): Promise<MediaCapabilities> {
  return requestJson<MediaCapabilities>("/api/tools/media/capabilities");
}

export function fetchYoutubeInfo(
  payload: YoutubeInfoPayload
): Promise<YoutubeVideoInfo> {
  return requestJson<YoutubeVideoInfo>("/api/tools/media/youtube/info", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function enqueueYoutubeDownload(
  payload: YoutubeDownloadPayload
): Promise<JobRecord> {
  return requestJson<JobRecord>("/api/tools/media/youtube/download", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

async function postMediaMultipart(
  path: string,
  form: FormData
): Promise<JobRecord> {
  const response = await fetch(path, {
    method: "POST",
    body: form,
  });
  return parseResponse<JobRecord>(response);
}

export function enqueueFfmpegTrim(
  file: File,
  params: { start: string; end: string; precise: boolean }
): Promise<JobRecord> {
  const form = new FormData();
  form.append("start", params.start);
  form.append("end", params.end);
  form.append("precise", params.precise ? "true" : "false");
  form.append("file", file);
  return postMediaMultipart("/api/tools/media/trim", form);
}

export function enqueueFfmpegExtractAudio(
  file: File,
  format: FfmpegAudioFormat
): Promise<JobRecord> {
  const form = new FormData();
  form.append("format", format);
  form.append("file", file);
  return postMediaMultipart("/api/tools/media/extract-audio", form);
}

export function enqueueFfmpegToGif(
  file: File,
  params: { start: string; duration: number; fps: number; width: number }
): Promise<JobRecord> {
  const form = new FormData();
  form.append("start", params.start);
  form.append("duration", String(params.duration));
  form.append("fps", String(params.fps));
  form.append("width", String(params.width));
  form.append("file", file);
  return postMediaMultipart("/api/tools/media/to-gif", form);
}

export function enqueueFfmpegCompress(
  file: File,
  targetMb: number
): Promise<JobRecord> {
  const form = new FormData();
  form.append("target_mb", String(targetMb));
  form.append("file", file);
  return postMediaMultipart("/api/tools/media/compress", form);
}

export function enqueueFfmpegSequenceToMp4(
  zipFile: File,
  params: { fps: number; crf: number }
): Promise<JobRecord> {
  const form = new FormData();
  form.append("fps", String(params.fps));
  form.append("crf", String(params.crf));
  form.append("file", zipFile);
  return postMediaMultipart("/api/tools/media/sequence-to-mp4", form);
}

export function fetchDocsCapabilities(): Promise<DocsCapabilities> {
  return requestJson<DocsCapabilities>("/api/tools/docs/capabilities");
}

export function enqueuePdfToDocx(
  file: File,
  params: { mode: PdfConvertMode; outputFormat: AiStructureOutput }
): Promise<JobRecord> {
  const form = new FormData();
  form.append("mode", params.mode);
  form.append("output_format", params.outputFormat);
  form.append("file", file);
  return postMediaMultipart("/api/tools/docs/pdf-to-docx", form);
}

export function enqueueDocxToPdf(file: File): Promise<JobRecord> {
  const form = new FormData();
  form.append("file", file);
  return postMediaMultipart("/api/tools/docs/docx-to-pdf", form);
}

export function fetchDocValidationReport(
  jobId: string
): Promise<StructureValidationReport> {
  return requestJson<StructureValidationReport>(
    `/api/tools/docs/jobs/${jobId}/report`
  );
}

export function previewMdToPdf(
  payload: MdToPdfPayload
): Promise<MdToPdfPreviewResponse> {
  return requestJson<MdToPdfPreviewResponse>(
    "/api/tools/docs/md-to-pdf/preview",
    {
      method: "POST",
      body: JSON.stringify(payload),
    }
  );
}

export function enqueueMdToPdf(payload: MdToPdfPayload): Promise<JobRecord> {
  return requestJson<JobRecord>("/api/tools/docs/md-to-pdf", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export async function convertMarkitdownFiles(
  files: File[],
  useAiPdfCleanup: boolean,
  engine: MarkitdownEngine = "rust"
): Promise<MarkitdownBatchResponse> {
  const form = new FormData();
  form.append("use_ai_pdf_cleanup", useAiPdfCleanup ? "true" : "false");
  form.append("engine", engine);
  for (const file of files) {
    form.append("file", file);
  }
  const response = await fetch("/api/tools/docs/markitdown", {
    method: "POST",
    body: form,
  });
  return parseResponse<MarkitdownBatchResponse>(response);
}

export function updateCliPath(
  toolKey: string,
  customPath: string
): Promise<CliProbeResult[]> {
  return requestJson<CliProbeResult[]>("/api/system/cli-paths", {
    method: "PUT",
    body: JSON.stringify({
      tool_key: toolKey,
      custom_path: customPath,
    }),
  });
}

export function fetchAppPreferences(): Promise<AppPreferences> {
  return requestJson<AppPreferences>("/api/system/preferences");
}

export function updateAppPreferences(
  payload: Partial<Omit<AppPreferences, "hard_max_upload_mb">>
): Promise<AppPreferences> {
  return requestJson<AppPreferences>("/api/system/preferences", {
    method: "PUT",
    body: JSON.stringify(payload),
  });
}

export async function organizePdfFile(
  file: File,
  plan: OrganizePageSpec[]
): Promise<PdfToolResponse> {
  const form = new FormData();
  form.append("plan", JSON.stringify(plan));
  form.append("file", file);
  const response = await fetch("/api/tools/pdf/organize", {
    method: "POST",
    body: form,
  });
  return parseResponse<PdfToolResponse>(response);
}

export async function inspectPdfFile(file: File): Promise<PdfInspectResponse> {
  const form = new FormData();
  form.append("file", file);
  const response = await fetch("/api/tools/pdf/inspect", {
    method: "POST",
    body: form,
  });
  return parseResponse<PdfInspectResponse>(response);
}

export async function mergePdfFiles(files: File[]): Promise<PdfToolResponse> {
  const form = new FormData();
  for (const file of files) {
    form.append("file", file);
  }
  const response = await fetch("/api/tools/pdf/merge", {
    method: "POST",
    body: form,
  });
  return parseResponse<PdfToolResponse>(response);
}

export async function splitPdfFile(
  file: File,
  ranges: string
): Promise<PdfToolResponse> {
  const form = new FormData();
  form.append("ranges", ranges);
  form.append("file", file);
  const response = await fetch("/api/tools/pdf/split", {
    method: "POST",
    body: form,
  });
  return parseResponse<PdfToolResponse>(response);
}

export async function rotatePdfFile(
  file: File,
  angle: 90 | 180 | 270,
  pages?: string
): Promise<PdfToolResponse> {
  const form = new FormData();
  form.append("angle", String(angle));
  if (pages && pages.trim()) {
    form.append("pages", pages.trim());
  }
  form.append("file", file);
  const response = await fetch("/api/tools/pdf/rotate", {
    method: "POST",
    body: form,
  });
  return parseResponse<PdfToolResponse>(response);
}

export async function watermarkPdfFile(
  file: File,
  params: {
    text: string;
    fontSize: number;
    position: WatermarkPosition;
    pages?: string;
  }
): Promise<PdfToolResponse> {
  const form = new FormData();
  form.append("text", params.text);
  form.append("font_size", String(params.fontSize));
  form.append("position", params.position);
  if (params.pages && params.pages.trim()) {
    form.append("pages", params.pages.trim());
  }
  form.append("file", file);
  const response = await fetch("/api/tools/pdf/watermark", {
    method: "POST",
    body: form,
  });
  return parseResponse<PdfToolResponse>(response);
}

export async function compressPdfFile(file: File): Promise<PdfToolResponse> {
  const form = new FormData();
  form.append("file", file);
  const response = await fetch("/api/tools/pdf/compress", {
    method: "POST",
    body: form,
  });
  return parseResponse<PdfToolResponse>(response);
}

export function scanDuplicateFiles(payload: {
  root_dir: string;
  min_size_bytes?: number;
  max_depth?: number;
  include_hidden?: boolean;
}): Promise<DuplicateScanResponse> {
  return requestJson<DuplicateScanResponse>("/api/tools/files/duplicates/scan", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function trashDuplicateFiles(payload: {
  root_dir: string;
  paths: string[];
}): Promise<TrashFilesResponse> {
  return requestJson<TrashFilesResponse>("/api/tools/files/duplicates/trash", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function previewBatchRename(payload: {
  root_dir: string;
  include_subdirs?: boolean;
  find_pattern?: string;
  replace_with?: string;
  use_regex?: boolean;
  prefix?: string;
  suffix?: string;
  lowercase?: boolean;
  counter_start?: number;
  counter_pad?: number;
}): Promise<RenamePreviewResponse> {
  return requestJson<RenamePreviewResponse>("/api/tools/files/rename/preview", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function applyBatchRename(payload: {
  root_dir: string;
  operations: RenamePair[];
}): Promise<RenameApplyResponse> {
  return requestJson<RenameApplyResponse>("/api/tools/files/rename/apply", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function undoBatchRename(undoId: string): Promise<RenameUndoResponse> {
  return requestJson<RenameUndoResponse>("/api/tools/files/rename/undo", {
    method: "POST",
    body: JSON.stringify({ undo_id: undoId }),
  });
}

export function fetchRenameHistory(): Promise<UndoBatchSummary[]> {
  return requestJson<UndoBatchSummary[]>("/api/tools/files/rename/history");
}

export function analyzeDiskUsage(payload: {
  root_dir: string;
  max_depth?: number;
  top_n?: number;
}): Promise<DiskUsageResponse> {
  return requestJson<DiskUsageResponse>("/api/tools/files/disk-usage", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function inspectPemCertificates(pem: string): Promise<InspectCertResponse> {
  return requestJson<InspectCertResponse>("/api/tools/certs/inspect", {
    method: "POST",
    body: JSON.stringify({ pem }),
  });
}

export function generateSelfSignedCert(payload: {
  common_name: string;
  organization?: string;
  san_entries?: string[];
  validity_days?: number;
  is_ca?: boolean;
  key_type?: CertKeyType;
}): Promise<SelfSignedCertResponse> {
  return requestJson<SelfSignedCertResponse>("/api/tools/certs/self-signed", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function generateKeypair(
  algorithm: KeypairAlgorithm
): Promise<GenerateKeypairResponse> {
  return requestJson<GenerateKeypairResponse>("/api/tools/certs/keypair", {
    method: "POST",
    body: JSON.stringify({ algorithm }),
  });
}

export function fetchSpecialistCapabilities(): Promise<SpecialistCapabilities> {
  return requestJson<SpecialistCapabilities>("/api/tools/specialist/capabilities");
}

export function convertEvmUnits(
  amount: string,
  unit: EvmUnit
): Promise<EvmUnitsResponse> {
  return requestJson<EvmUnitsResponse>("/api/tools/specialist/evm/units", {
    method: "POST",
    body: JSON.stringify({ amount, unit }),
  });
}

export function checksumEvmAddress(address: string): Promise<EvmAddressResponse> {
  return requestJson<EvmAddressResponse>("/api/tools/specialist/evm/address", {
    method: "POST",
    body: JSON.stringify({ address }),
  });
}

export function computeEvmKeccak(
  input: string,
  isHex: boolean
): Promise<EvmKeccakResponse> {
  return requestJson<EvmKeccakResponse>("/api/tools/specialist/evm/keccak", {
    method: "POST",
    body: JSON.stringify({ input, is_hex: isHex }),
  });
}

export function decodeEvmCalldata(
  calldata: string,
  signature?: string
): Promise<EvmCalldataResponse> {
  return requestJson<EvmCalldataResponse>("/api/tools/specialist/evm/calldata", {
    method: "POST",
    body: JSON.stringify({
      calldata,
      signature: signature && signature.trim() ? signature.trim() : undefined,
    }),
  });
}

export async function inspectGlbFile(file: File): Promise<GlbInspectResponse> {
  const form = new FormData();
  form.append("file", file);
  const response = await fetch("/api/tools/specialist/glb/inspect", {
    method: "POST",
    body: form,
  });
  return parseResponse<GlbInspectResponse>(response);
}

export async function runLocalOcr(
  file: File,
  lang: string
): Promise<OcrResultResponse> {
  const form = new FormData();
  form.append("lang", lang);
  form.append("file", file);
  const response = await fetch("/api/tools/specialist/ocr", {
    method: "POST",
    body: form,
  });
  return parseResponse<OcrResultResponse>(response);
}

export function runMarkdownQa(payload: {
  markdown: string;
  mode: MarkdownQaMode;
  question?: string;
}): Promise<MarkdownQaResponse> {
  return requestJson<MarkdownQaResponse>("/api/tools/specialist/markdown-qa", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function fetchImageCapabilities(): Promise<ImageCapabilities> {
  return requestJson<ImageCapabilities>("/api/tools/images/capabilities");
}

export async function preprocessImage(
  file: File | null,
  opts: {
    sourceJobId?: string;
    sourcePreprocessId?: string;
    crop?: CropRect | null;
    knockoutMode: KnockoutMode;
    knockoutColor?: string;
    fadeInkColor?: string;
    knockoutTolerance: number;
    knockoutEdgeOnly: boolean;
    smoothRadius: number;
    quantizeColors: number | null;
    paletteRemap?: Record<string, string>;
  }
): Promise<PreprocessResponse> {
  const form = new FormData();
  form.append("knockout_mode", opts.knockoutMode);
  if (
    (opts.knockoutMode === "pick_color" || opts.knockoutMode === "soft_alpha") &&
    opts.knockoutColor
  ) {
    form.append("knockout_color", opts.knockoutColor);
  }
  if (opts.knockoutMode === "soft_alpha" && opts.fadeInkColor) {
    form.append("fade_ink_color", opts.fadeInkColor);
  }
  form.append("knockout_tolerance", String(opts.knockoutTolerance));
  form.append("knockout_edge_only", opts.knockoutEdgeOnly ? "true" : "false");
  form.append("smooth_radius", String(opts.smoothRadius));
  form.append(
    "quantize_colors",
    opts.quantizeColors === null ? "off" : String(opts.quantizeColors)
  );
  if (opts.paletteRemap && Object.keys(opts.paletteRemap).length > 0) {
    form.append("palette_remap", JSON.stringify(opts.paletteRemap));
  }
  if (opts.crop) {
    form.append("crop_x", String(opts.crop.x));
    form.append("crop_y", String(opts.crop.y));
    form.append("crop_w", String(opts.crop.width));
    form.append("crop_h", String(opts.crop.height));
  }
  if (opts.sourcePreprocessId) {
    form.append("source_preprocess_id", opts.sourcePreprocessId);
  } else if (opts.sourceJobId) {
    form.append("source_job_id", opts.sourceJobId);
  } else if (file) {
    form.append("file", file);
  }

  const response = await fetch("/api/tools/images/preprocess", {
    method: "POST",
    body: form,
  });
  return parseResponse<PreprocessResponse>(response);
}

export async function enqueueImageUpscale(
  file: File | null,
  opts: {
    model: UpscaleModel;
    scale: 2 | 3 | 4;
    sourcePreprocessId?: string;
  }
): Promise<JobRecord> {
  const form = new FormData();
  form.append("model", opts.model);
  form.append("scale", String(opts.scale));
  if (opts.sourcePreprocessId) {
    form.append("source_preprocess_id", opts.sourcePreprocessId);
  } else if (file) {
    form.append("file", file);
  }
  const response = await fetch("/api/tools/images/upscale", {
    method: "POST",
    body: form,
  });
  return parseResponse<JobRecord>(response);
}

export async function vectorizeImage(
  file: File | null,
  opts: {
    preset: VectorizePreset;
    colorPrecision?: number;
    filterSpeckle?: number;
    maxTraceDim?: number;
    groupByColor?: boolean;
    sourceJobId?: string;
    sourcePreprocessId?: string;
  }
): Promise<VectorizeResponse> {
  const form = new FormData();
  form.append("preset", opts.preset);
  if (opts.colorPrecision !== undefined) {
    form.append("color_precision", String(opts.colorPrecision));
  }
  if (opts.filterSpeckle !== undefined) {
    form.append("filter_speckle", String(opts.filterSpeckle));
  }
  if (opts.maxTraceDim !== undefined) {
    form.append("max_trace_dim", String(opts.maxTraceDim));
  }
  if (opts.groupByColor !== undefined) {
    form.append("group_by_color", opts.groupByColor ? "true" : "false");
  }
  if (opts.sourcePreprocessId) {
    form.append("source_preprocess_id", opts.sourcePreprocessId);
  } else if (opts.sourceJobId) {
    form.append("source_job_id", opts.sourceJobId);
  }
  if (file && !opts.sourcePreprocessId && !opts.sourceJobId) {
    form.append("file", file);
  }

  const response = await fetch("/api/tools/images/vectorize", {
    method: "POST",
    body: form,
  });
  return parseResponse<VectorizeResponse>(response);
}

export async function convertImageToPixelCode(
  file: File,
  opts: {
    format: PixelCodeFormat;
    targetWidth: number;
    pixelSizePx?: number;
    filter?: PixelResizeFilter;
    invert1Bit?: boolean;
  }
): Promise<PixelCodeResponse> {
  const form = new FormData();
  form.append("format", opts.format);
  form.append("target_width", String(opts.targetWidth));
  if (opts.pixelSizePx !== undefined) {
    form.append("pixel_size_px", String(opts.pixelSizePx));
  }
  if (opts.filter) {
    form.append("filter", opts.filter);
  }
  if (opts.invert1Bit !== undefined) {
    form.append("invert_1bit", opts.invert1Bit ? "true" : "false");
  }
  form.append("file", file);

  const response = await fetch("/api/tools/images/pixel-code", {
    method: "POST",
    body: form,
  });
  return parseResponse<PixelCodeResponse>(response);
}

export function refineSvgWithAi(payload: {
  svg: string;
  mode: SvgRefineMode;
  instruction?: string;
}): Promise<RefineSvgResponse> {
  return requestJson<RefineSvgResponse>("/api/tools/images/vectorize/refine-ai", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function fetchSystemLogs(params?: {
  level?: string;
  q?: string;
  limit?: number;
}): Promise<LogsResponse> {
  const qs = new URLSearchParams();
  if (params?.level && params.level !== "all") {
    qs.set("level", params.level);
  }
  if (params?.q && params.q.trim()) {
    qs.set("q", params.q.trim());
  }
  if (typeof params?.limit === "number") {
    qs.set("limit", String(params.limit));
  }
  const suffix = qs.toString() ? `?${qs.toString()}` : "";
  return requestJson<LogsResponse>(`/api/system/logs${suffix}`);
}

export function clearSystemLogs(): Promise<ClearLogsResponse> {
  return requestJson<ClearLogsResponse>("/api/system/logs", {
    method: "DELETE",
  });
}
