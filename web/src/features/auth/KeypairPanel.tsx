import { useState } from "react";
import { StatusTag } from "../../components/StatusTag";
import { generateKeypair } from "../../lib/api";
import type { GenerateKeypairResponse, KeypairAlgorithm } from "../../lib/types";

const ALGORITHMS: Array<{ id: KeypairAlgorithm; label: string; detail: string }> = [
  { id: "ed25519", label: "Ed25519", detail: "Modern fast digital signatures (256-bit)" },
  { id: "x25519", label: "X25519", detail: "Elliptic-curve Diffie-Hellman key exchange" },
  { id: "ecdsa_p256", label: "ECDSA P-256", detail: "NIST P-256 for TLS, JWT ES256 & WebCrypto" },
  { id: "rsa_2048", label: "RSA 2048", detail: "Widely compatible 2048-bit RSA keypair" },
  { id: "rsa_4096", label: "RSA 4096", detail: "High-security 4096-bit RSA (takes ~1-2s)" },
];

function downloadPem(filename: string, content: string) {
  const blob = new Blob([content], { type: "application/x-pem-file" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function KeypairPanel() {
  const [algorithm, setAlgorithm] = useState<KeypairAlgorithm>("ed25519");
  const [busy, setBusy] = useState<boolean>(false);
  const [result, setResult] = useState<GenerateKeypairResponse | null>(null);
  const [showPrivate, setShowPrivate] = useState<boolean>(false);
  const [formatView, setFormatView] = useState<"pem" | "jwk">("pem");
  const [copied, setCopied] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function handleGenerate() {
    setError(null);
    setBusy(true);
    try {
      const next = await generateKeypair(algorithm);
      setResult(next);
      setShowPrivate(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Keypair generation failed.");
    } finally {
      setBusy(false);
    }
  }

  async function handleCopy(tag: string, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(tag);
      setTimeout(() => setCopied(null), 1600);
    } catch {
      setError("Clipboard permission denied. Copy the key manually.");
    }
  }

  return (
    <div className="space-y-5">
      <section className="wb-panel p-4 sm:p-5 space-y-4">
        <div className="flex flex-wrap items-center gap-2">
          <StatusTag tone="ok" label="EPHEMERAL IN-MEMORY ONLY" />
          <StatusTag tone="neutral" label="ZERO DISK PERSISTENCE" />
          <StatusTag tone="neutral" label="PEM + JWK" />
        </div>

        <div
          className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-5"
          role="group"
          aria-label="Keypair algorithm"
        >
          {ALGORITHMS.map((item) => {
            const active = algorithm === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setAlgorithm(item.id)}
                aria-pressed={active}
                className="min-h-[44px] rounded-[4px] border px-3 py-2 text-left cursor-pointer"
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
                <div className="text-sm font-semibold">{item.label}</div>
                <div className="text-xs opacity-85">{item.detail}</div>
              </button>
            );
          })}
        </div>

        <div className="flex justify-end">
          <button
            type="button"
            disabled={busy}
            onClick={() => void handleGenerate()}
            className="wb-btn-primary min-h-[44px]"
          >
            {busy ? "Generating Keypair..." : "Generate Keypair"}
          </button>
        </div>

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
      </section>

      {!result ? (
        <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          Choose an algorithm above and click Generate Keypair to create an ephemeral cryptographic keypair in PEM and JWK formats.
        </section>
      ) : (
        <section className="wb-panel p-4 sm:p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-1 min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-semibold">
                  {result.algorithm.toUpperCase()} ({result.key_bits}-bit)
                </h2>
                <StatusTag tone="ok" label="READY" />
              </div>
              <p className="font-mono text-xs break-all" style={{ color: "var(--text-secondary)" }}>
                SHA-256: {result.fingerprint_sha256}
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => setFormatView(formatView === "pem" ? "jwk" : "pem")}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                Format: {formatView.toUpperCase()}
              </button>
              <button
                type="button"
                onClick={() => setShowPrivate((prev) => !prev)}
                className="wb-btn-secondary text-xs min-h-[44px]"
              >
                {showPrivate ? "Hide Private Key" : "Reveal Private Key"}
              </button>
            </div>
          </div>

          <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
            {result.ephemeral_notice}
          </p>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <div className="space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-xs font-semibold">
                  Public Key ({formatView.toUpperCase()})
                </span>
                <div className="flex gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      void handleCopy(
                        "pub",
                        formatView === "pem"
                          ? result.public_key_pem
                          : JSON.stringify(result.public_jwk, null, 2)
                      )
                    }
                    className="wb-btn-secondary text-xs min-h-[44px]"
                  >
                    {copied === "pub" ? "Copied" : "Copy Public"}
                  </button>
                  {formatView === "pem" && (
                    <button
                      type="button"
                      onClick={() => downloadPem(`${result.algorithm}-public.pem`, result.public_key_pem)}
                      className="wb-btn-secondary text-xs min-h-[44px]"
                    >
                      Download .pem
                    </button>
                  )}
                </div>
              </div>
              <pre
                className="max-h-64 overflow-auto rounded-[4px] border p-3 font-mono text-xs"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {formatView === "pem"
                  ? result.public_key_pem
                  : JSON.stringify(result.public_jwk, null, 2)}
              </pre>
            </div>

            <div className="space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-xs font-semibold">
                  Private Key ({formatView.toUpperCase()})
                </span>
                <div className="flex gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      void handleCopy(
                        "priv",
                        formatView === "pem"
                          ? result.private_key_pem
                          : JSON.stringify(result.private_jwk, null, 2)
                      )
                    }
                    className="wb-btn-secondary text-xs min-h-[44px]"
                  >
                    {copied === "priv" ? "Copied" : "Copy Private"}
                  </button>
                  {formatView === "pem" && (
                    <button
                      type="button"
                      onClick={() => downloadPem(`${result.algorithm}-private.pem`, result.private_key_pem)}
                      className="wb-btn-secondary text-xs min-h-[44px]"
                    >
                      Download .pem
                    </button>
                  )}
                </div>
              </div>
              <pre
                className="max-h-64 overflow-auto rounded-[4px] border p-3 font-mono text-xs"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {showPrivate
                  ? formatView === "pem"
                    ? result.private_key_pem
                    : JSON.stringify(result.private_jwk, null, 2)
                  : "Private key hidden. Click Reveal Private Key or Copy Private above."}
              </pre>
            </div>
          </div>
        </section>
      )}
    </div>
  );
}
