import { useEffect, useState } from "react";
import {
  checksumEvmAddress,
  computeEvmKeccak,
  convertEvmUnits,
  decodeEvmCalldata,
  fetchSpecialistCapabilities,
  inspectGlbFile,
  runLocalOcr,
  runMarkdownQa,
} from "../../lib/api";
import type {
  EvmAddressResponse,
  EvmCalldataResponse,
  EvmKeccakResponse,
  EvmUnit,
  EvmUnitsResponse,
  GlbInspectResponse,
  MarkdownQaMode,
  MarkdownQaResponse,
  OcrResultResponse,
  SpecialistCapabilities,
} from "../../lib/types";

type SpecialistSubTab = "evm" | "glb" | "ocr" | "markdown-qa";

const SUB_TABS: Array<{ id: SpecialistSubTab; label: string }> = [
  { id: "evm", label: "EVM Toolkit" },
  { id: "glb", label: "GLB 3D Inspector" },
  { id: "ocr", label: "Local OCR" },
  { id: "markdown-qa", label: "Markdown Q&A" },
];

const SAMPLE_ERC20_CALLDATA =
  "0xa9059cbb0000000000000000000000005aaeb6053f3e94c9b9a09f33669435e7ef1beaed0000000000000000000000000000000000000000000000000de0b6b3a7640000";

const SAMPLE_MARKDOWN_NOTES = `# Sprint 5 Engineering Notes

## Key Decisions
- Keep DevBox bound strictly to 127.0.0.1 for local-only security.
- Use pure-Rust crates where practical and shell-free Command::new orchestration for external CLIs.

## Open Action Items
- Run final cargo clippy and workspace tests before tagging v1.0.
- Document optional Tauri desktop bundling steps in README.md.
`;

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}

function createMinimalDemoGlbFile(): File {
  const gltfJson = JSON.stringify({
    asset: { version: "2.0", generator: "DevBox-Demo-GLB" },
    scenes: [{ nodes: [0] }],
    nodes: [{ mesh: 0, name: "WorkbenchTriangle" }],
    meshes: [
      {
        name: "DemoTriangleMesh",
        primitives: [{ attributes: { POSITION: 0 }, mode: 4 }],
      },
    ],
    accessors: [
      {
        componentType: 5126,
        count: 3,
        type: "VEC3",
        min: [0, 0, 0],
        max: [1, 1, 0],
      },
    ],
    materials: [{ name: "SlateMaterial" }],
  });

  const encoder = new TextEncoder();
  const rawJson = encoder.encode(gltfJson);
  const paddedLen = Math.ceil(rawJson.length / 4) * 4;
  const totalLen = 12 + 8 + paddedLen;

  const buffer = new ArrayBuffer(totalLen);
  const view = new DataView(buffer);
  const bytes = new Uint8Array(buffer);

  // Header: magic "glTF", version 2, total length
  bytes[0] = 0x67;
  bytes[1] = 0x6c;
  bytes[2] = 0x54;
  bytes[3] = 0x46;
  view.setUint32(4, 2, true);
  view.setUint32(8, totalLen, true);

  // Chunk 0: JSON
  view.setUint32(12, paddedLen, true);
  view.setUint32(16, 0x4e4f534a, true);
  bytes.set(rawJson, 20);
  for (let i = rawJson.length; i < paddedLen; i += 1) {
    bytes[20 + i] = 0x20;
  }

  return new File([buffer], "demo-triangle.glb", {
    type: "model/gltf-binary",
  });
}

export function SpecialistPage() {
  const [subTab, setSubTab] = useState<SpecialistSubTab>("evm");
  const [caps, setCaps] = useState<SpecialistCapabilities | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // EVM Toolkit state
  const [unitAmount, setUnitAmount] = useState("1.5");
  const [unitKind, setUnitKind] = useState<EvmUnit>("ether");
  const [unitResult, setUnitResult] = useState<EvmUnitsResponse | null>(null);
  const [unitError, setUnitError] = useState<string | null>(null);
  const [unitLoading, setUnitLoading] = useState(false);

  const [addressInput, setAddressInput] = useState(
    "0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed"
  );
  const [addressResult, setAddressResult] = useState<EvmAddressResponse | null>(
    null
  );
  const [addressError, setAddressError] = useState<string | null>(null);
  const [addressLoading, setAddressLoading] = useState(false);

  const [keccakInput, setKeccakInput] = useState("transfer(address,uint256)");
  const [keccakIsHex, setKeccakIsHex] = useState(false);
  const [keccakResult, setKeccakResult] = useState<EvmKeccakResponse | null>(
    null
  );
  const [keccakError, setKeccakError] = useState<string | null>(null);
  const [keccakLoading, setKeccakLoading] = useState(false);

  const [calldataInput, setCalldataInput] = useState("");
  const [calldataSig, setCalldataSig] = useState("");
  const [calldataResult, setCalldataResult] =
    useState<EvmCalldataResponse | null>(null);
  const [calldataError, setCalldataError] = useState<string | null>(null);
  const [calldataLoading, setCalldataLoading] = useState(false);

  // GLB Inspector state
  const [glbFile, setGlbFile] = useState<File | null>(null);
  const [glbResult, setGlbResult] = useState<GlbInspectResponse | null>(null);
  const [glbError, setGlbError] = useState<string | null>(null);
  const [glbLoading, setGlbLoading] = useState(false);

  // Local OCR state
  const [ocrFile, setOcrFile] = useState<File | null>(null);
  const [ocrLang, setOcrLang] = useState("eng");
  const [ocrResult, setOcrResult] = useState<OcrResultResponse | null>(null);
  const [ocrError, setOcrError] = useState<string | null>(null);
  const [ocrLoading, setOcrLoading] = useState(false);

  // Markdown Q&A state
  const [mdInput, setMdInput] = useState("");
  const [mdMode, setMdMode] = useState<MarkdownQaMode>("summarize");
  const [mdQuestion, setMdQuestion] = useState("");
  const [mdResult, setMdResult] = useState<MarkdownQaResponse | null>(null);
  const [mdError, setMdError] = useState<string | null>(null);
  const [mdLoading, setMdLoading] = useState(false);

  useEffect(() => {
    let active = true;
    fetchSpecialistCapabilities()
      .then((res) => {
        if (active) setCaps(res);
      })
      .catch(() => {
        // Non-fatal capability probe
      });
    return () => {
      active = false;
    };
  }, []);

  async function copyText(id: string, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedId(id);
      window.setTimeout(() => setCopiedId(null), 1500);
    } catch {
      // Ignore clipboard failures in headless contexts
    }
  }

  async function handleConvertUnits(e?: React.FormEvent) {
    if (e) e.preventDefault();
    setUnitLoading(true);
    setUnitError(null);
    try {
      const res = await convertEvmUnits(unitAmount, unitKind);
      setUnitResult(res);
    } catch (err) {
      setUnitResult(null);
      setUnitError(err instanceof Error ? err.message : "Unit conversion failed.");
    } finally {
      setUnitLoading(false);
    }
  }

  async function handleChecksumAddress(e?: React.FormEvent) {
    if (e) e.preventDefault();
    setAddressLoading(true);
    setAddressError(null);
    try {
      const res = await checksumEvmAddress(addressInput);
      setAddressResult(res);
    } catch (err) {
      setAddressResult(null);
      setAddressError(
        err instanceof Error ? err.message : "Address validation failed."
      );
    } finally {
      setAddressLoading(false);
    }
  }

  async function handleKeccak(e?: React.FormEvent) {
    if (e) e.preventDefault();
    setKeccakLoading(true);
    setKeccakError(null);
    try {
      const res = await computeEvmKeccak(keccakInput, keccakIsHex);
      setKeccakResult(res);
    } catch (err) {
      setKeccakResult(null);
      setKeccakError(
        err instanceof Error ? err.message : "Keccak-256 hash failed."
      );
    } finally {
      setKeccakLoading(false);
    }
  }

  async function handleDecodeCalldata(
    overrideCalldata?: string,
    overrideSig?: string
  ) {
    const raw = overrideCalldata ?? calldataInput;
    const sig = overrideSig ?? calldataSig;
    setCalldataLoading(true);
    setCalldataError(null);
    try {
      const res = await decodeEvmCalldata(raw, sig);
      setCalldataResult(res);
    } catch (err) {
      setCalldataResult(null);
      setCalldataError(
        err instanceof Error ? err.message : "Calldata decode failed."
      );
    } finally {
      setCalldataLoading(false);
    }
  }

  async function handleLoadErc20Sample() {
    setCalldataInput(SAMPLE_ERC20_CALLDATA);
    setCalldataSig("transfer(address,uint256)");
    await handleDecodeCalldata(SAMPLE_ERC20_CALLDATA, "transfer(address,uint256)");
  }

  async function runGlbInspection(target: File) {
    setGlbFile(target);
    setGlbLoading(true);
    setGlbError(null);
    try {
      const res = await inspectGlbFile(target);
      setGlbResult(res);
    } catch (err) {
      setGlbResult(null);
      setGlbError(
        err instanceof Error ? err.message : "GLB inspection failed."
      );
    } finally {
      setGlbLoading(false);
    }
  }

  async function handleRunOcr(e: React.FormEvent) {
    e.preventDefault();
    if (!ocrFile) {
      setOcrError("Select a PNG, JPEG, or WebP image first.");
      return;
    }
    setOcrLoading(true);
    setOcrError(null);
    try {
      const res = await runLocalOcr(ocrFile, ocrLang);
      setOcrResult(res);
    } catch (err) {
      setOcrResult(null);
      setOcrError(err instanceof Error ? err.message : "Local OCR failed.");
    } finally {
      setOcrLoading(false);
    }
  }

  async function handleRunMarkdownQa(e: React.FormEvent) {
    e.preventDefault();
    setMdLoading(true);
    setMdError(null);
    try {
      const res = await runMarkdownQa({
        markdown: mdInput,
        mode: mdMode,
        question: mdMode === "qa" ? mdQuestion : undefined,
      });
      setMdResult(res);
    } catch (err) {
      setMdResult(null);
      setMdError(err instanceof Error ? err.message : "Markdown Q&A failed.");
    } finally {
      setMdLoading(false);
    }
  }

  return (
    <div className="space-y-6">
      <header className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">
            Specialist Tools
          </h1>
          <p className="mt-1 text-sm" style={{ color: "var(--text-secondary)" }}>
            Offline EVM unit/checksum/calldata utilities, pure-Rust GLB 3D asset
            inspection, local Tesseract OCR, and opt-in AI Markdown Q&A.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2 font-mono text-xs">
          <span
            className="rounded-[4px] border px-2.5 py-1"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-default)",
              color: caps?.tesseract_available
                ? "var(--status-ok)"
                : "var(--text-secondary)",
            }}
          >
            TESSERACT: {caps ? (caps.tesseract_available ? "READY" : "NOT INSTALLED") : "..."}
          </span>
          <span
            className="rounded-[4px] border px-2.5 py-1"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-default)",
              color: caps?.gltf_transform_available
                ? "var(--status-ok)"
                : "var(--text-secondary)",
            }}
          >
            GLTF-TRANSFORM: {caps ? (caps.gltf_transform_available ? "READY" : "OPTIONAL") : "..."}
          </span>
          <span
            className="rounded-[4px] border px-2.5 py-1"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-default)",
              color:
                caps && caps.ai_backend !== "none"
                  ? "var(--status-ok)"
                  : "var(--text-secondary)",
            }}
          >
            AI: {caps ? caps.ai_backend.toUpperCase() : "..."}
          </span>
        </div>
      </header>

      <div
        role="tablist"
        aria-label="Specialist workbench tools"
        className="flex flex-wrap gap-2 border-b pb-3"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        {SUB_TABS.map((tab) => {
          const active = subTab === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setSubTab(tab.id)}
              className="min-h-[44px] rounded-[4px] border px-4 py-2 text-sm font-medium cursor-pointer"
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
              {tab.label}
            </button>
          );
        })}
      </div>

      {subTab === "evm" && (
        <div className="space-y-6">
          <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
            {/* Unit Converter */}
            <section className="wb-card space-y-4 p-4">
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-sm font-semibold uppercase tracking-wide">
                  Wei / Gwei / Ether Converter
                </h2>
                <span
                  className="font-mono text-xs"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Exact u128
                </span>
              </div>

              <form onSubmit={handleConvertUnits} className="space-y-3">
                <div className="flex flex-col gap-2 sm:flex-row">
                  <input
                    type="text"
                    value={unitAmount}
                    onChange={(e) => setUnitAmount(e.target.value)}
                    placeholder="1.5"
                    aria-label="EVM unit amount"
                    className="wb-input flex-1 font-mono text-sm min-h-[44px]"
                  />
                  <select
                    value={unitKind}
                    onChange={(e) => setUnitKind(e.target.value as EvmUnit)}
                    aria-label="Source EVM unit"
                    className="wb-input font-mono text-sm min-h-[44px] sm:w-32"
                  >
                    <option value="ether">ether</option>
                    <option value="gwei">gwei</option>
                    <option value="wei">wei</option>
                  </select>
                  <button
                    type="submit"
                    disabled={unitLoading}
                    className="wb-btn-primary min-h-[44px]"
                  >
                    {unitLoading ? "Converting..." : "Convert"}
                  </button>
                </div>
              </form>

              {unitError && (
                <p className="text-sm" style={{ color: "var(--status-error)" }}>
                  {unitError}
                </p>
              )}

              {unitResult ? (
                <dl className="space-y-2 font-mono text-xs tabular-nums">
                  {[
                    { id: "wei", label: "Wei", val: unitResult.wei },
                    { id: "gwei", label: "Gwei", val: unitResult.gwei },
                    { id: "ether", label: "Ether", val: unitResult.ether },
                    { id: "wei_hex", label: "Wei (Hex)", val: unitResult.wei_hex },
                  ].map((row) => (
                    <div
                      key={row.id}
                      className="flex items-center justify-between gap-2 rounded-[4px] border px-3 py-2"
                      style={{
                        backgroundColor: "var(--bg-elevated)",
                        borderColor: "var(--border-subtle)",
                      }}
                    >
                      <div className="min-w-0">
                        <dt
                          className="text-[11px] uppercase"
                          style={{ color: "var(--text-secondary)" }}
                        >
                          {row.label}
                        </dt>
                        <dd className="break-all font-medium">{row.val}</dd>
                      </div>
                      <button
                        type="button"
                        onClick={() => copyText(row.id, row.val)}
                        className="wb-btn-secondary shrink-0 min-h-[44px] px-3 text-xs"
                      >
                        {copiedId === row.id ? "Copied" : "Copy"}
                      </button>
                    </div>
                  ))}
                </dl>
              ) : (
                <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                  Enter a decimal or integer value and click Convert for exact
                  18-decimal precision without floating-point rounding.
                </p>
              )}
            </section>

            {/* EIP-55 Address Checksum */}
            <section className="wb-card space-y-4 p-4">
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-sm font-semibold uppercase tracking-wide">
                  EIP-55 Address Checksum
                </h2>
                <span
                  className="font-mono text-xs"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Keccak-256
                </span>
              </div>

              <form onSubmit={handleChecksumAddress} className="space-y-3">
                <div className="flex flex-col gap-2 sm:flex-row">
                  <input
                    type="text"
                    value={addressInput}
                    onChange={(e) => setAddressInput(e.target.value)}
                    placeholder="0x..."
                    aria-label="EVM address"
                    className="wb-input flex-1 font-mono text-sm min-h-[44px]"
                  />
                  <button
                    type="submit"
                    disabled={addressLoading}
                    className="wb-btn-primary min-h-[44px]"
                  >
                    {addressLoading ? "Checking..." : "Checksum"}
                  </button>
                </div>
              </form>

              {addressError && (
                <p className="text-sm" style={{ color: "var(--status-error)" }}>
                  {addressError}
                </p>
              )}

              {addressResult ? (
                <div className="space-y-2 font-mono text-xs">
                  <div
                    className="flex items-center justify-between gap-2 rounded-[4px] border px-3 py-2"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <div className="min-w-0">
                      <div
                        className="text-[11px] uppercase"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        Checksummed (EIP-55)
                      </div>
                      <div className="break-all font-medium">
                        {addressResult.checksummed}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() =>
                        copyText("eip55", addressResult.checksummed)
                      }
                      className="wb-btn-secondary shrink-0 min-h-[44px] px-3 text-xs"
                    >
                      {copiedId === "eip55" ? "Copied" : "Copy"}
                    </button>
                  </div>
                  <div
                    className="rounded-[4px] border px-3 py-2"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                      color: addressResult.input_matches_checksum
                        ? "var(--status-ok)"
                        : "var(--text-secondary)",
                    }}
                  >
                    Input casing status:{" "}
                    {addressResult.input_matches_checksum
                      ? "Already valid EIP-55 mixed-case checksum."
                      : "Differs from canonical EIP-55 checksum casing."}
                  </div>
                </div>
              ) : (
                <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                  Paste any 20-byte hex address (with or without 0x prefix) to
                  compute and verify its EIP-55 checksum.
                </p>
              )}
            </section>
          </div>

          {/* Keccak-256 & 4-Byte Selector */}
          <section className="wb-card space-y-4 p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-semibold uppercase tracking-wide">
                Keccak-256 & 4-Byte Function Selector
              </h2>
              <label className="flex items-center gap-2 text-xs font-mono cursor-pointer min-h-[44px]">
                <input
                  type="checkbox"
                  checked={keccakIsHex}
                  onChange={(e) => setKeccakIsHex(e.target.checked)}
                />
                Interpret input as raw hex bytes
              </label>
            </div>

            <form
              onSubmit={handleKeccak}
              className="flex flex-col gap-2 sm:flex-row"
            >
              <input
                type="text"
                value={keccakInput}
                onChange={(e) => setKeccakInput(e.target.value)}
                placeholder="transfer(address,uint256)"
                aria-label="Keccak input"
                className="wb-input flex-1 font-mono text-sm min-h-[44px]"
              />
              <button
                type="submit"
                disabled={keccakLoading}
                className="wb-btn-primary min-h-[44px]"
              >
                {keccakLoading ? "Hashing..." : "Compute Keccak-256"}
              </button>
            </form>

            {keccakError && (
              <p className="text-sm" style={{ color: "var(--status-error)" }}>
                {keccakError}
              </p>
            )}

            {keccakResult && (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-3 font-mono text-xs">
                <div
                  className="rounded-[4px] border px-3 py-2"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <div
                    className="text-[11px] uppercase"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    4-Byte Selector
                  </div>
                  <div className="mt-0.5 font-semibold">
                    {keccakResult.selector_4byte}
                  </div>
                </div>
                <div
                  className="sm:col-span-2 flex items-center justify-between gap-2 rounded-[4px] border px-3 py-2"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <div className="min-w-0">
                    <div
                      className="text-[11px] uppercase"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      Keccak-256 ({keccakResult.byte_length} bytes)
                    </div>
                    <div className="mt-0.5 break-all">
                      {keccakResult.keccak256}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => copyText("keccak", keccakResult.keccak256)}
                    className="wb-btn-secondary shrink-0 min-h-[44px] px-3 text-xs"
                  >
                    {copiedId === "keccak" ? "Copied" : "Copy"}
                  </button>
                </div>
              </div>
            )}
          </section>

          {/* ABI Calldata Decoder */}
          <section className="wb-card space-y-4 p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-semibold uppercase tracking-wide">
                ABI Calldata Word Decoder
              </h2>
              <button
                type="button"
                onClick={handleLoadErc20Sample}
                className="wb-btn-secondary min-h-[44px] text-xs font-mono"
              >
                Load ERC-20 Transfer Sample
              </button>
            </div>

            <div className="space-y-3">
              <textarea
                rows={3}
                value={calldataInput}
                onChange={(e) => setCalldataInput(e.target.value)}
                placeholder="0xa9059cbb..."
                aria-label="ABI calldata hex"
                className="wb-input w-full font-mono text-xs"
              />
              <div className="flex flex-col gap-2 sm:flex-row">
                <input
                  type="text"
                  value={calldataSig}
                  onChange={(e) => setCalldataSig(e.target.value)}
                  placeholder="Optional signature check, e.g. transfer(address,uint256)"
                  aria-label="Optional function signature"
                  className="wb-input flex-1 font-mono text-sm min-h-[44px]"
                />
                <button
                  type="button"
                  disabled={calldataLoading}
                  onClick={() => handleDecodeCalldata()}
                  className="wb-btn-primary min-h-[44px]"
                >
                  {calldataLoading ? "Decoding..." : "Decode Calldata"}
                </button>
              </div>
            </div>

            {calldataError && (
              <p className="text-sm" style={{ color: "var(--status-error)" }}>
                {calldataError}
              </p>
            )}

            {calldataResult ? (
              <div className="space-y-3">
                <div className="flex flex-wrap gap-3 font-mono text-xs tabular-nums">
                  <span
                    className="rounded-[4px] border px-2.5 py-1"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    Selector: {calldataResult.selector}
                  </span>
                  <span
                    className="rounded-[4px] border px-2.5 py-1"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    Words: {calldataResult.word_count} ({calldataResult.payload_bytes} bytes)
                  </span>
                  {calldataResult.signature_matches !== null && (
                    <span
                      className="rounded-[4px] border px-2.5 py-1"
                      style={{
                        backgroundColor: "var(--bg-elevated)",
                        borderColor: "var(--border-subtle)",
                        color: calldataResult.signature_matches
                          ? "var(--status-ok)"
                          : "var(--status-error)",
                      }}
                    >
                      Signature Match:{" "}
                      {calldataResult.signature_matches
                        ? "YES"
                        : `NO (expected ${calldataResult.expected_selector})`}
                    </span>
                  )}
                </div>

                {calldataResult.words.length > 0 && (
                  <div className="overflow-x-auto rounded-[4px] border" style={{ borderColor: "var(--border-subtle)" }}>
                    <table className="w-full text-left font-mono text-xs tabular-nums">
                      <thead
                        style={{
                          backgroundColor: "var(--bg-elevated)",
                          color: "var(--text-secondary)",
                        }}
                      >
                        <tr>
                          <th className="px-3 py-2">#</th>
                          <th className="px-3 py-2">32-Byte Word (Hex)</th>
                          <th className="px-3 py-2">Decoded Hints</th>
                        </tr>
                      </thead>
                      <tbody>
                        {calldataResult.words.map((word) => (
                          <tr
                            key={word.index}
                            className="border-t align-top"
                            style={{ borderColor: "var(--border-subtle)" }}
                          >
                            <td className="px-3 py-2 whitespace-nowrap">
                              [{word.index}] +{word.byte_offset}
                            </td>
                            <td className="px-3 py-2 break-all">{word.raw_hex}</td>
                            <td className="px-3 py-2 space-y-1">
                              {word.as_address && (
                                <div className="break-all">
                                  <span style={{ color: "var(--text-secondary)" }}>
                                    addr:{" "}
                                  </span>
                                  {word.as_address}
                                </div>
                              )}
                              {word.as_uint_dec && (
                                <div className="break-all">
                                  <span style={{ color: "var(--text-secondary)" }}>
                                    uint:{" "}
                                  </span>
                                  {word.as_uint_dec}
                                </div>
                              )}
                              {word.ascii_hint && (
                                <div className="break-all">
                                  <span style={{ color: "var(--text-secondary)" }}>
                                    ascii:{" "}
                                  </span>
                                  &quot;{word.ascii_hint}&quot;
                                </div>
                              )}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            ) : (
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Paste raw transaction calldata (at least 4 bytes) or load the
                ERC-20 sample to inspect the selector and 32-byte ABI words.
              </p>
            )}
          </section>
        </div>
      )}

      {subTab === "glb" && (
        <section className="wb-card space-y-4 p-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 className="text-sm font-semibold uppercase tracking-wide">
                GLB 3D Asset Inspector (Pure Rust glTF 2.0)
              </h2>
              <p
                className="mt-0.5 text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                Reads binary .glb chunks locally to report meshes, vertices,
                triangles, materials, textures, animations, and bounding box.
              </p>
            </div>
            <button
              type="button"
              disabled={glbLoading}
              onClick={() => runGlbInspection(createMinimalDemoGlbFile())}
              className="wb-btn-secondary min-h-[44px] text-xs font-mono"
            >
              Load Demo Triangle GLB
            </button>
          </div>

          <div className="flex flex-col gap-3 sm:flex-row sm:items-center">
            <input
              type="file"
              accept=".glb,model/gltf-binary"
              aria-label="Upload GLB 3D asset"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) {
                  void runGlbInspection(f);
                }
              }}
              className="wb-input flex-1 text-sm min-h-[44px]"
            />
            {glbFile && (
              <span
                className="font-mono text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                {glbFile.name} ({formatBytes(glbFile.size)})
              </span>
            )}
          </div>

          {glbLoading && (
            <p className="font-mono text-xs" style={{ color: "var(--text-secondary)" }}>
              Parsing binary glTF chunks...
            </p>
          )}

          {glbError && (
            <p className="text-sm" style={{ color: "var(--status-error)" }}>
              {glbError}
            </p>
          )}

          {glbResult ? (
            <div className="space-y-4">
              <div className="grid grid-cols-2 gap-3 sm:grid-cols-4 font-mono text-xs tabular-nums">
                {[
                  { label: "glTF Version", value: `v${glbResult.gltf_version}` },
                  { label: "File Size", value: formatBytes(glbResult.file_bytes) },
                  { label: "Meshes", value: String(glbResult.mesh_count) },
                  { label: "Primitives", value: String(glbResult.primitive_count) },
                  { label: "Vertices", value: glbResult.total_vertices.toLocaleString() },
                  { label: "Triangles", value: glbResult.total_triangles.toLocaleString() },
                  { label: "Materials", value: String(glbResult.material_count) },
                  { label: "Animations", value: String(glbResult.animation_count) },
                ].map((stat) => (
                  <div
                    key={stat.label}
                    className="rounded-[4px] border p-3"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <div
                      className="text-[11px] uppercase"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {stat.label}
                    </div>
                    <div className="mt-1 text-base font-semibold">{stat.value}</div>
                  </div>
                ))}
              </div>

              <div
                className="grid grid-cols-1 gap-3 sm:grid-cols-2 rounded-[4px] border p-3 font-mono text-xs"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div>
                  <span style={{ color: "var(--text-secondary)" }}>Generator: </span>
                  {glbResult.generator ?? "Not specified"}
                </div>
                <div>
                  <span style={{ color: "var(--text-secondary)" }}>
                    Scenes / Nodes:{" "}
                  </span>
                  {glbResult.scene_count} / {glbResult.node_count}
                </div>
                <div>
                  <span style={{ color: "var(--text-secondary)" }}>
                    Textures / Embedded Images:{" "}
                  </span>
                  {glbResult.texture_count} / {glbResult.image_count} (
                  {formatBytes(glbResult.embedded_image_bytes)})
                </div>
                <div>
                  <span style={{ color: "var(--text-secondary)" }}>BIN Chunk: </span>
                  {formatBytes(glbResult.bin_chunk_bytes)}
                </div>
                {glbResult.bounds_min && glbResult.bounds_max && (
                  <div className="sm:col-span-2 break-all">
                    <span style={{ color: "var(--text-secondary)" }}>
                      Bounds Min / Max:{" "}
                    </span>
                    [{glbResult.bounds_min.map((n) => n.toFixed(3)).join(", ")}] to [
                    {glbResult.bounds_max.map((n) => n.toFixed(3)).join(", ")}]
                  </div>
                )}
                {glbResult.material_names.length > 0 && (
                  <div className="sm:col-span-2 break-all">
                    <span style={{ color: "var(--text-secondary)" }}>Materials: </span>
                    {glbResult.material_names.join(", ")}
                  </div>
                )}
                {glbResult.extensions_used.length > 0 && (
                  <div className="sm:col-span-2 break-all">
                    <span style={{ color: "var(--text-secondary)" }}>
                      Extensions Used:{" "}
                    </span>
                    {glbResult.extensions_used.join(", ")}
                  </div>
                )}
              </div>
            </div>
          ) : (
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Upload a binary .glb model (up to 50 MiB) or click Load Demo
              Triangle GLB to verify the pure-Rust glTF 2.0 inspector.
            </p>
          )}
        </section>
      )}

      {subTab === "ocr" && (
        <section className="wb-card space-y-4 p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold uppercase tracking-wide">
                Local OCR (Tesseract CLI)
              </h2>
              <p
                className="mt-0.5 text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                Extracts text from PNG, JPEG, or WebP screenshots locally with
                strict magic-byte checks and shell-free Command::new arguments.
              </p>
            </div>
          </div>

          {caps && !caps.tesseract_available && (
            <div
              className="flex flex-wrap items-center justify-between gap-3 rounded-[4px] border p-3 text-xs"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-default)",
              }}
            >
              <div className="space-y-1">
                <div className="font-semibold">
                  Tesseract OCR is not detected in PATH
                </div>
                <div
                  className="font-mono break-all"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {caps.tesseract_install_hint}
                </div>
              </div>
              <button
                type="button"
                onClick={() =>
                  copyText("tess_hint", caps.tesseract_install_hint)
                }
                className="wb-btn-secondary min-h-[44px] font-mono text-xs"
              >
                {copiedId === "tess_hint" ? "Copied" : "Copy Install Cmd"}
              </button>
            </div>
          )}

          <form onSubmit={handleRunOcr} className="space-y-3">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <div className="sm:col-span-2">
                <label className="block text-xs font-medium mb-1">
                  Image File (PNG / JPEG / WebP, max 20 MiB)
                </label>
                <input
                  type="file"
                  accept="image/png,image/jpeg,image/webp"
                  onChange={(e) => setOcrFile(e.target.files?.[0] ?? null)}
                  className="wb-input w-full text-sm min-h-[44px]"
                />
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">
                  Language Code
                </label>
                <input
                  type="text"
                  value={ocrLang}
                  onChange={(e) => setOcrLang(e.target.value)}
                  placeholder="eng or eng+ind"
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>
            </div>

            <button
              type="submit"
              disabled={ocrLoading}
              className="wb-btn-primary min-h-[44px]"
            >
              {ocrLoading ? "Running OCR..." : "Extract Text"}
            </button>
          </form>

          {ocrError && (
            <p className="text-sm" style={{ color: "var(--status-error)" }}>
              {ocrError}
            </p>
          )}

          {ocrResult ? (
            <div className="space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-xs tabular-nums">
                <span style={{ color: "var(--text-secondary)" }}>
                  {ocrResult.filename} | lang={ocrResult.lang} |{" "}
                  {ocrResult.word_count} words | {ocrResult.duration_ms} ms
                </span>
                <button
                  type="button"
                  onClick={() => copyText("ocr_text", ocrResult.text)}
                  className="wb-btn-secondary min-h-[44px] text-xs"
                >
                  {copiedId === "ocr_text" ? "Copied" : "Copy Text"}
                </button>
              </div>
              <pre
                className="overflow-x-auto whitespace-pre-wrap rounded-[4px] border p-3 font-mono text-xs"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {ocrResult.text || "(No text detected in image.)"}
              </pre>
            </div>
          ) : (
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Upload a screenshot or scanned document image and specify
              Tesseract language packs (for example: eng or eng+ind).
            </p>
          )}
        </section>
      )}

      {subTab === "markdown-qa" && (
        <section className="wb-card space-y-4 p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold uppercase tracking-wide">
                Markdown Summary & Q&A (Opt-in AI Layer)
              </h2>
              <p
                className="mt-0.5 text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                Uses your configured AI backend in AI Settings (#ai) to
                summarize Markdown notes, extract action items, or answer
                grounded questions.
              </p>
            </div>
            <button
              type="button"
              onClick={() => setMdInput(SAMPLE_MARKDOWN_NOTES)}
              className="wb-btn-secondary min-h-[44px] text-xs font-mono"
            >
              Load Sample Notes
            </button>
          </div>

          <form onSubmit={handleRunMarkdownQa} className="space-y-3">
            <div className="flex flex-wrap gap-2">
              {(
                [
                  { id: "summarize", label: "Summarize" },
                  { id: "extract_actions", label: "Extract Actions" },
                  { id: "qa", label: "Ask Question (Q&A)" },
                ] as Array<{ id: MarkdownQaMode; label: string }>
              ).map((m) => {
                const active = mdMode === m.id;
                return (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => setMdMode(m.id)}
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

            {mdMode === "qa" && (
              <input
                type="text"
                value={mdQuestion}
                onChange={(e) => setMdQuestion(e.target.value)}
                placeholder="Ask a specific question grounded in the Markdown below..."
                aria-label="Question about Markdown"
                className="wb-input w-full text-sm min-h-[44px]"
              />
            )}

            <textarea
              rows={8}
              value={mdInput}
              onChange={(e) => setMdInput(e.target.value)}
              placeholder="# Paste Markdown notes here..."
              aria-label="Markdown document"
              className="wb-input w-full font-mono text-xs"
            />

            <button
              type="submit"
              disabled={mdLoading}
              className="wb-btn-primary min-h-[44px]"
            >
              {mdLoading ? "Running AI..." : "Run Markdown AI"}
            </button>
          </form>

          {mdError && (
            <p className="text-sm" style={{ color: "var(--status-error)" }}>
              {mdError}
            </p>
          )}

          {mdResult ? (
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-xs tabular-nums">
                <span style={{ color: "var(--text-secondary)" }}>
                  {mdResult.provider} ({mdResult.model}) | {mdResult.latency_ms} ms |{" "}
                  {mdResult.stats.heading_count} headings |{" "}
                  {mdResult.stats.word_count} words |{" "}
                  {mdResult.stats.code_block_count} code blocks
                </span>
                <button
                  type="button"
                  onClick={() => copyText("md_answer", mdResult.answer)}
                  className="wb-btn-secondary min-h-[44px] text-xs"
                >
                  {copiedId === "md_answer" ? "Copied" : "Copy Output"}
                </button>
              </div>
              <pre
                className="overflow-x-auto whitespace-pre-wrap rounded-[4px] border p-3 font-mono text-xs"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {mdResult.answer}
              </pre>
            </div>
          ) : (
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Disabled by default until you enable OpenAI-Compatible API or
              Antigravity CLI in AI Settings (#ai).
            </p>
          )}
        </section>
      )}
    </div>
  );
}
