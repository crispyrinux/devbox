import { useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { inspectJwt } from "../../lib/api";
import type { JwtInspectResponse } from "../../lib/types";

const ALGORITHM_OPTIONS = [
  { value: "", label: "Auto from header" },
  { value: "HS256", label: "HS256 (HMAC SHA-256)" },
  { value: "HS384", label: "HS384 (HMAC SHA-384)" },
  { value: "HS512", label: "HS512 (HMAC SHA-512)" },
  { value: "RS256", label: "RS256 (RSA PKCS#1 v1.5)" },
  { value: "RS384", label: "RS384 (RSA PKCS#1 v1.5)" },
  { value: "RS512", label: "RS512 (RSA PKCS#1 v1.5)" },
  { value: "ES256", label: "ES256 (ECDSA P-256)" },
  { value: "ES384", label: "ES384 (ECDSA P-384)" },
  { value: "EdDSA", label: "EdDSA (Ed25519)" },
];

function signatureTagProps(
  status: JwtInspectResponse["verification_status"]
): { tone: "ok" | "err" | "neutral"; label: string } {
  if (status === "valid") return { tone: "ok", label: "[VERIFIED]" };
  if (status === "invalid") return { tone: "err", label: "[INVALID SIGNATURE]" };
  return { tone: "neutral", label: "[UNVERIFIED]" };
}

function timingTagProps(
  status: JwtInspectResponse["timing"]["status"]
): { tone: "ok" | "err" | "neutral"; label: string } {
  if (status === "active") return { tone: "ok", label: "[ACTIVE]" };
  if (status === "expired") return { tone: "err", label: "[EXPIRED]" };
  if (status === "not_yet_valid") return { tone: "err", label: "[NOT YET VALID]" };
  return { tone: "neutral", label: "[NO EXPIRY]" };
}

function formatExpiryDelta(secs: number | null): string {
  if (secs === null) return "Not set";
  const abs = Math.abs(secs);
  const mins = Math.floor(abs / 60);
  const hours = Math.floor(abs / 3600);
  const days = Math.floor(abs / 86400);

  let span = `${abs}s`;
  if (days >= 1) span = `${days}d`;
  else if (hours >= 1) span = `${hours}h`;
  else if (mins >= 1) span = `${mins}m`;

  return secs >= 0 ? `in ${span}` : `${span} ago`;
}

export function JwtPanel() {
  const [token, setToken] = useState("");
  const [secretOrPem, setSecretOrPem] = useState("");
  const [algorithm, setAlgorithm] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<JwtInspectResponse | null>(null);
  const [copiedBlock, setCopiedBlock] = useState<"header" | "claims" | null>(
    null
  );

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!token.trim()) {
      setError("Paste a JWT token before inspecting.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = await inspectJwt({
        token: token.trim(),
        secret_or_pem: secretOrPem.trim() || undefined,
        algorithm: algorithm || undefined,
      });
      setResult(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to inspect JWT.");
      setResult(null);
    } finally {
      setLoading(false);
    }
  }

  async function handleCopyJson(block: "header" | "claims", value: unknown) {
    try {
      await navigator.clipboard.writeText(JSON.stringify(value, null, 2));
      setCopiedBlock(block);
      window.setTimeout(() => {
        setCopiedBlock((current) => (current === block ? null : current));
      }, 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  const sigTag = result ? signatureTagProps(result.verification_status) : null;
  const timeTag = result ? timingTagProps(result.timing.status) : null;

  return (
    <div className="space-y-5">
      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4">
        <div>
          <h2 className="text-base font-semibold">JWT Decoder &amp; Verifier</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Decode header and payload claims locally, inspect expiry timestamps, and verify HS/RS/ES/EdDSA signatures.
          </p>
        </div>

        <div>
          <label
            htmlFor="jwt-token-input"
            className="mb-1 block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            JWT token
          </label>
          <textarea
            id="jwt-token-input"
            rows={4}
            value={token}
            onChange={(e) => {
              setToken(e.target.value);
              if (error) setError(null);
            }}
            placeholder="eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9..."
            className="wb-input w-full font-mono text-sm"
          />
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
          <div className="md:col-span-8">
            <label
              htmlFor="jwt-secret-input"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Secret or PEM public key (optional)
            </label>
            <textarea
              id="jwt-secret-input"
              rows={3}
              value={secretOrPem}
              onChange={(e) => setSecretOrPem(e.target.value)}
              placeholder="HMAC secret string or -----BEGIN PUBLIC KEY----- PEM block"
              className="wb-input w-full font-mono text-sm"
            />
          </div>

          <div className="md:col-span-4 space-y-3">
            <div>
              <label
                htmlFor="jwt-algorithm-select"
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Verification algorithm
              </label>
              <select
                id="jwt-algorithm-select"
                value={algorithm}
                onChange={(e) => setAlgorithm(e.target.value)}
                className="wb-input w-full"
              >
                {ALGORITHM_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>

            <div className="flex flex-wrap gap-2">
              <button type="submit" disabled={loading} className="wb-btn-primary">
                {loading ? "Inspecting..." : "Inspect Token"}
              </button>
              <button
                type="button"
                disabled={loading}
                onClick={() => {
                  setToken("");
                  setSecretOrPem("");
                  setAlgorithm("");
                  setResult(null);
                  setError(null);
                }}
                className="wb-btn-secondary"
              >
                Clear
              </button>
            </div>
          </div>
        </div>

        {error && (
          <div
            role="alert"
            className="rounded-[4px] border px-3 py-2 text-sm"
            style={{
              borderColor: "var(--status-err)",
              color: "var(--status-err)",
              backgroundColor: "var(--bg-elevated)",
            }}
          >
            {error}
          </div>
        )}
      </form>

      {!result && !loading && (
        <div
          className="wb-panel p-5 text-sm"
          style={{ color: "var(--text-secondary)" }}
        >
          Paste a JWT token above to decode its header, payload claims, and expiry timestamps.
        </div>
      )}

      {result && sigTag && timeTag && (
        <section aria-label="JWT inspection result" className="space-y-4">
          <div className="wb-panel p-4 sm:p-5 space-y-3">
            <div className="flex flex-wrap items-center gap-2">
              <StatusTag tone={sigTag.tone} label={sigTag.label} />
              <StatusTag tone={timeTag.tone} label={timeTag.label} />
              <span
                className="font-mono text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                alg: {result.algorithm}
              </span>
            </div>

            <p className="text-sm">{result.verification_detail}</p>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3 pt-1">
              <div
                className="rounded-[4px] border p-3"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div
                  className="text-xs font-medium"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Issued at (iat)
                </div>
                <div className="mt-1 break-all font-mono text-xs tabular-nums">
                  {result.timing.iat ?? "Not set"}
                </div>
              </div>

              <div
                className="rounded-[4px] border p-3"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div
                  className="text-xs font-medium"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Not before (nbf)
                </div>
                <div className="mt-1 break-all font-mono text-xs tabular-nums">
                  {result.timing.nbf ?? "Not set"}
                </div>
              </div>

              <div
                className="rounded-[4px] border p-3"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div
                  className="text-xs font-medium"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Expires (exp)
                </div>
                <div className="mt-1 break-all font-mono text-xs tabular-nums">
                  {result.timing.exp ?? "Not set"}
                </div>
                {result.timing.expires_in_secs !== null && (
                  <div
                    className="mt-0.5 font-mono text-xs tabular-nums"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {formatExpiryDelta(result.timing.expires_in_secs)}
                  </div>
                )}
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <div className="wb-panel min-w-0 p-4 space-y-2">
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-sm font-semibold">Header</h3>
                <button
                  type="button"
                  onClick={() => handleCopyJson("header", result.header)}
                  className="wb-btn-secondary text-xs"
                >
                  {copiedBlock === "header" ? "Copied" : "Copy JSON"}
                </button>
              </div>
              <pre
                className="max-w-full overflow-x-auto rounded-[4px] border p-3 font-mono text-xs"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {JSON.stringify(result.header, null, 2)}
              </pre>
            </div>

            <div className="wb-panel min-w-0 p-4 space-y-2">
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-sm font-semibold">Payload Claims</h3>
                <button
                  type="button"
                  onClick={() => handleCopyJson("claims", result.claims)}
                  className="wb-btn-secondary text-xs"
                >
                  {copiedBlock === "claims" ? "Copied" : "Copy JSON"}
                </button>
              </div>
              <pre
                className="max-w-full overflow-x-auto rounded-[4px] border p-3 font-mono text-xs"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {JSON.stringify(result.claims, null, 2)}
              </pre>
            </div>
          </div>
        </section>
      )}
    </div>
  );
}
