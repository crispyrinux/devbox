import { useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { generateSelfSignedCert, inspectPemCertificates } from "../../lib/api";
import type {
  CertKeyType,
  InspectCertResponse,
  InspectedCertificate,
  SelfSignedCertResponse,
} from "../../lib/types";

type CertMode = "inspect" | "generate";

function downloadTextBlob(filename: string, content: string) {
  const blob = new Blob([content], { type: "application/x-pem-file" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function CertSummaryCard({ cert }: { cert: InspectedCertificate }) {
  const allSans = [
    ...cert.san_dns.map((v) => `DNS:${v}`),
    ...cert.san_ips.map((v) => `IP:${v}`),
    ...cert.san_uris.map((v) => `URI:${v}`),
    ...cert.san_emails.map((v) => `EMAIL:${v}`),
  ];

  return (
    <div
      className="rounded-[4px] border p-4 space-y-3"
      style={{
        backgroundColor: "var(--bg-elevated)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <span className="font-semibold text-sm">Certificate #{cert.index}</span>
          <StatusTag tone="neutral" label={cert.version.toUpperCase()} />
          <StatusTag
            tone={cert.is_expired ? "err" : "ok"}
            label={cert.is_expired ? "EXPIRED / NOT YET VALID" : `VALID (${cert.days_remaining}d left)`}
          />
          {cert.is_ca && <StatusTag tone="accent" label="CA" />}
        </div>
        <span className="font-mono text-xs" style={{ color: "var(--text-secondary)" }}>
          {cert.public_key_algorithm}
          {cert.public_key_bits ? ` (${cert.public_key_bits}-bit)` : ""} | {cert.signature_algorithm}
        </span>
      </div>

      <dl className="grid grid-cols-1 gap-2 text-xs font-mono sm:grid-cols-2">
        <div>
          <dt style={{ color: "var(--text-secondary)" }}>Subject</dt>
          <dd className="break-all">{cert.subject}</dd>
        </div>
        <div>
          <dt style={{ color: "var(--text-secondary)" }}>Issuer</dt>
          <dd className="break-all">{cert.issuer}</dd>
        </div>
        <div>
          <dt style={{ color: "var(--text-secondary)" }}>Not Before</dt>
          <dd>{cert.not_before}</dd>
        </div>
        <div>
          <dt style={{ color: "var(--text-secondary)" }}>Not After</dt>
          <dd>{cert.not_after}</dd>
        </div>
        <div className="sm:col-span-2">
          <dt style={{ color: "var(--text-secondary)" }}>Serial Number</dt>
          <dd className="break-all">{cert.serial_hex}</dd>
        </div>
        <div className="sm:col-span-2">
          <dt style={{ color: "var(--text-secondary)" }}>SHA-256 Fingerprint</dt>
          <dd className="break-all">{cert.sha256_fingerprint}</dd>
        </div>
      </dl>

      {allSans.length > 0 && (
        <div className="space-y-1">
          <span className="block text-xs" style={{ color: "var(--text-secondary)" }}>
            Subject Alternative Names (SANs)
          </span>
          <div className="flex flex-wrap gap-1.5">
            {allSans.map((san) => (
              <span key={san} className="wb-chip font-mono text-xs">
                {san}
              </span>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

export function CertificatesPanel() {
  const [mode, setMode] = useState<CertMode>("inspect");

  // Inspect state
  const [pemInput, setPemInput] = useState<string>("");
  const [inspectBusy, setInspectBusy] = useState<boolean>(false);
  const [inspectResult, setInspectResult] = useState<InspectCertResponse | null>(null);

  // Self-signed generator state
  const [commonName, setCommonName] = useState<string>("localhost");
  const [organization, setOrganization] = useState<string>("DevBox Local Dev");
  const [sanText, setSanText] = useState<string>("localhost, 127.0.0.1, ::1");
  const [validityDays, setValidityDays] = useState<number>(365);
  const [keyType, setKeyType] = useState<CertKeyType>("ecdsa_p256");
  const [isCa, setIsCa] = useState<boolean>(false);
  const [genBusy, setGenBusy] = useState<boolean>(false);
  const [genResult, setGenResult] = useState<SelfSignedCertResponse | null>(null);

  const [copiedLabel, setCopiedLabel] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function handleCopy(label: string, text: string) {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedLabel(label);
      setTimeout(() => setCopiedLabel(null), 1600);
    } catch {
      setError("Clipboard permission denied. Copy the PEM text manually.");
    }
  }

  async function handleInspect(e: FormEvent) {
    e.preventDefault();
    setError(null);
    if (!pemInput.trim()) {
      setError("Paste a PEM certificate (-----BEGIN CERTIFICATE-----) first.");
      return;
    }
    setInspectBusy(true);
    try {
      const res = await inspectPemCertificates(pemInput);
      setInspectResult(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed inspecting PEM certificate.");
    } finally {
      setInspectBusy(false);
    }
  }

  async function handleGenerate(e: FormEvent) {
    e.preventDefault();
    setError(null);
    if (!commonName.trim()) {
      setError("Common Name (CN) is required.");
      return;
    }

    const sanEntries = sanText
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);

    setGenBusy(true);
    try {
      const res = await generateSelfSignedCert({
        common_name: commonName.trim(),
        organization: organization.trim() || undefined,
        san_entries: sanEntries,
        validity_days: validityDays,
        is_ca: isCa,
        key_type: keyType,
      });
      setGenResult(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed generating self-signed certificate.");
    } finally {
      setGenBusy(false);
    }
  }

  return (
    <div className="space-y-5">
      <section className="wb-panel p-4 sm:p-5 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <StatusTag tone="ok" label="PURE RUST X.509" />
          <StatusTag tone="neutral" label="EPHEMERAL IN-MEMORY" />
        </div>

        <div className="flex flex-wrap gap-2" role="group" aria-label="Certificate tool mode">
          <button
            type="button"
            onClick={() => {
              setMode("inspect");
              setError(null);
            }}
            aria-pressed={mode === "inspect"}
            className="min-h-[44px] rounded-[4px] border px-3.5 text-sm font-medium cursor-pointer"
            style={
              mode === "inspect"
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
            Inspect PEM Chain
          </button>
          <button
            type="button"
            onClick={() => {
              setMode("generate");
              setError(null);
            }}
            aria-pressed={mode === "generate"}
            className="min-h-[44px] rounded-[4px] border px-3.5 text-sm font-medium cursor-pointer"
            style={
              mode === "generate"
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
            Generate Self-Signed Dev Cert
          </button>
        </div>
      </section>

      {error && (
        <div
          role="alert"
          className="rounded-[4px] border px-3 py-2.5 text-sm"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--status-err)",
            color: "var(--status-err)",
          }}
        >
          {error}
        </div>
      )}

      {mode === "inspect" ? (
        <div className="space-y-4">
          <form onSubmit={handleInspect} className="wb-panel p-4 sm:p-5 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <label
                htmlFor="cert-pem-input"
                className="text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                X.509 PEM certificate or fullchain (supports up to 10 certificates)
              </label>
              <button
                type="button"
                onClick={() => {
                  setPemInput("");
                  setInspectResult(null);
                  setError(null);
                }}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Clear
              </button>
            </div>
            <textarea
              id="cert-pem-input"
              rows={8}
              value={pemInput}
              onChange={(e) => setPemInput(e.target.value)}
              placeholder="-----BEGIN CERTIFICATE-----&#10;...&#10;-----END CERTIFICATE-----"
              className="wb-input w-full font-mono text-xs"
            />
            <div className="flex justify-end">
              <button type="submit" disabled={inspectBusy} className="wb-btn-primary min-h-[44px]">
                {inspectBusy ? "Inspecting..." : "Inspect PEM"}
              </button>
            </div>
          </form>

          {!inspectResult ? (
            <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
              Paste a PEM certificate above (or generate a self-signed dev certificate and click Send to Inspector) to decode Subject, Issuer, SANs, validity window, and SHA-256 fingerprint.
            </section>
          ) : (
            <section className="wb-panel p-4 sm:p-5 space-y-3">
              <h2 className="text-base font-semibold">
                Parsed Certificate Chain ({inspectResult.count})
              </h2>
              {inspectResult.certificates.map((cert) => (
                <CertSummaryCard key={cert.index} cert={cert} />
              ))}
            </section>
          )}
        </div>
      ) : (
        <div className="space-y-4">
          <form onSubmit={handleGenerate} className="wb-panel p-4 sm:p-5 space-y-4">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <label htmlFor="cert-cn" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  Common Name (CN)
                </label>
                <input
                  id="cert-cn"
                  type="text"
                  value={commonName}
                  onChange={(e) => setCommonName(e.target.value)}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>
              <div className="space-y-1.5">
                <label htmlFor="cert-org" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  Organization (optional)
                </label>
                <input
                  id="cert-org"
                  type="text"
                  value={organization}
                  onChange={(e) => setOrganization(e.target.value)}
                  className="wb-input w-full text-sm min-h-[44px]"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <div className="space-y-1.5 sm:col-span-2">
                <label htmlFor="cert-sans" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  SAN DNS names or IPs (comma separated)
                </label>
                <input
                  id="cert-sans"
                  type="text"
                  value={sanText}
                  onChange={(e) => setSanText(e.target.value)}
                  placeholder="localhost, 127.0.0.1, ::1"
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>
              <div className="space-y-1.5">
                <label htmlFor="cert-days" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  Validity days (1-825)
                </label>
                <input
                  id="cert-days"
                  type="number"
                  min={1}
                  max={825}
                  value={validityDays}
                  onChange={(e) => setValidityDays(Math.min(825, Math.max(1, Number(e.target.value) || 365)))}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <label htmlFor="cert-key-type" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  Signing key algorithm
                </label>
                <select
                  id="cert-key-type"
                  value={keyType}
                  onChange={(e) => setKeyType(e.target.value as CertKeyType)}
                  className="wb-input w-full min-h-[44px]"
                >
                  <option value="ecdsa_p256">ECDSA P-256 (Recommended)</option>
                  <option value="ed25519">Ed25519</option>
                  <option value="rsa_2048">RSA 2048-bit</option>
                </select>
              </div>
              <div className="flex items-end">
                <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
                  <input
                    type="checkbox"
                    checked={isCa}
                    onChange={(e) => setIsCa(e.target.checked)}
                    className="h-4 w-4 accent-[var(--accent-primary)]"
                  />
                  <span>Mark as Certificate Authority (CA:TRUE)</span>
                </label>
              </div>
            </div>

            <div className="flex justify-end">
              <button type="submit" disabled={genBusy} className="wb-btn-primary min-h-[44px]">
                {genBusy ? "Generating..." : "Generate Self-Signed Cert"}
              </button>
            </div>
          </form>

          {genResult && (
            <section className="wb-panel p-4 sm:p-5 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                  {genResult.ephemeral_notice}
                </p>
                <button
                  type="button"
                  onClick={() => {
                    setPemInput(genResult.certificate_pem);
                    setInspectResult({ count: 1, certificates: [genResult.inspected] });
                    setMode("inspect");
                  }}
                  className="wb-btn-secondary text-xs min-h-[44px]"
                >
                  Open in PEM Inspector
                </button>
              </div>

              <CertSummaryCard cert={genResult.inspected} />

              <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                <div className="space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-xs font-semibold">Certificate PEM</span>
                    <div className="flex gap-2">
                      <button
                        type="button"
                        onClick={() => void handleCopy("cert", genResult.certificate_pem)}
                        className="wb-btn-secondary text-xs min-h-[44px]"
                      >
                        {copiedLabel === "cert" ? "Copied" : "Copy Cert"}
                      </button>
                      <button
                        type="button"
                        onClick={() => downloadTextBlob(`${commonName.trim() || "dev"}.crt`, genResult.certificate_pem)}
                        className="wb-btn-secondary text-xs min-h-[44px]"
                      >
                        Download .crt
                      </button>
                    </div>
                  </div>
                  <pre
                    className="max-h-56 overflow-auto rounded-[4px] border p-3 font-mono text-xs"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    {genResult.certificate_pem}
                  </pre>
                </div>

                <div className="space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-xs font-semibold">Private Key PEM (PKCS#8)</span>
                    <div className="flex gap-2">
                      <button
                        type="button"
                        onClick={() => void handleCopy("key", genResult.private_key_pem)}
                        className="wb-btn-secondary text-xs min-h-[44px]"
                      >
                        {copiedLabel === "key" ? "Copied" : "Copy Key"}
                      </button>
                      <button
                        type="button"
                        onClick={() => downloadTextBlob(`${commonName.trim() || "dev"}.key`, genResult.private_key_pem)}
                        className="wb-btn-secondary text-xs min-h-[44px]"
                      >
                        Download .key
                      </button>
                    </div>
                  </div>
                  <pre
                    className="max-h-56 overflow-auto rounded-[4px] border p-3 font-mono text-xs"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    {genResult.private_key_pem}
                  </pre>
                </div>
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  );
}
