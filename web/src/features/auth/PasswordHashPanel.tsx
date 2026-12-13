import { useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { hashPassword, verifyPassword } from "../../lib/api";
import type {
  PasswordAlgorithm,
  PasswordHashResponse,
  PasswordVerifyResponse,
} from "../../lib/types";

export function PasswordHashPanel() {
  const [mode, setMode] = useState<"generate" | "verify">("generate");
  const [algorithm, setAlgorithm] = useState<PasswordAlgorithm>("argon2id");
  const [bcryptCostRaw, setBcryptCostRaw] = useState("10");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [verifyHashInput, setVerifyHashInput] = useState("");

  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [hashResult, setHashResult] = useState<PasswordHashResponse | null>(null);
  const [verifyResult, setVerifyResult] =
    useState<PasswordVerifyResponse | null>(null);
  const [copied, setCopied] = useState(false);

  async function handleGenerateSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!password) {
      setError("Password cannot be empty.");
      return;
    }

    const cost = Number.parseInt(bcryptCostRaw, 10);
    if (
      algorithm === "bcrypt" &&
      (Number.isNaN(cost) || cost < 4 || cost > 14)
    ) {
      setError("Bcrypt cost must be between 4 and 14.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = await hashPassword({
        algorithm,
        password,
        bcrypt_cost: algorithm === "bcrypt" ? cost : undefined,
      });
      setHashResult(data);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to generate password hash."
      );
    } finally {
      setLoading(false);
    }
  }

  async function handleVerifySubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!password) {
      setError("Password cannot be empty.");
      return;
    }
    if (!verifyHashInput.trim()) {
      setError("Paste a bcrypt or Argon2 hash string to verify.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = await verifyPassword({
        password,
        hash: verifyHashInput.trim(),
      });
      setVerifyResult(data);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to verify password hash."
      );
      setVerifyResult(null);
    } finally {
      setLoading(false);
    }
  }

  async function handleCopyHash() {
    if (!hashResult) return;
    try {
      await navigator.clipboard.writeText(hashResult.hash);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  function handleSendToVerify() {
    if (!hashResult) return;
    setVerifyHashInput(hashResult.hash);
    setVerifyResult(null);
    setError(null);
    setMode("verify");
  }

  return (
    <div className="space-y-5">
      <div className="wb-panel p-4 sm:p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold">
              Bcrypt &amp; Argon2id Password Hashing
            </h2>
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              Create seed password hashes for Prisma/GORM or verify plaintext passwords against stored hashes.
            </p>
          </div>

          <div
            role="group"
            aria-label="Password hash mode"
            className="flex items-center gap-2"
          >
            <button
              type="button"
              onClick={() => {
                setMode("generate");
                setError(null);
              }}
              aria-pressed={mode === "generate"}
              className="min-h-[44px] rounded-[4px] border px-3 py-2 text-sm font-medium cursor-pointer"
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
              Generate Hash
            </button>
            <button
              type="button"
              onClick={() => {
                setMode("verify");
                setError(null);
              }}
              aria-pressed={mode === "verify"}
              className="min-h-[44px] rounded-[4px] border px-3 py-2 text-sm font-medium cursor-pointer"
              style={
                mode === "verify"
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
              Verify Password
            </button>
          </div>
        </div>

        {mode === "generate" ? (
          <form onSubmit={handleGenerateSubmit} className="space-y-3" noValidate>
            <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
              <div className="md:col-span-4">
                <label
                  htmlFor="pw-algorithm"
                  className="mb-1 block text-xs font-medium"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Algorithm
                </label>
                <select
                  id="pw-algorithm"
                  value={algorithm}
                  onChange={(e) =>
                    setAlgorithm(e.target.value as PasswordAlgorithm)
                  }
                  className="wb-input w-full"
                >
                  <option value="argon2id">Argon2id (recommended)</option>
                  <option value="bcrypt">Bcrypt ($2b$)</option>
                </select>
              </div>

              {algorithm === "bcrypt" && (
                <div className="md:col-span-3">
                  <label
                    htmlFor="pw-bcrypt-cost"
                    className="mb-1 block text-xs font-medium"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Bcrypt cost (4 to 14)
                  </label>
                  <input
                    id="pw-bcrypt-cost"
                    type="number"
                    min={4}
                    max={14}
                    value={bcryptCostRaw}
                    onChange={(e) => setBcryptCostRaw(e.target.value)}
                    className="wb-input w-full font-mono tabular-nums"
                  />
                </div>
              )}

              <div
                className={
                  algorithm === "bcrypt" ? "md:col-span-5" : "md:col-span-8"
                }
              >
                <label
                  htmlFor="pw-gen-input"
                  className="mb-1 block text-xs font-medium"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Plaintext password
                </label>
                <div className="flex gap-2">
                  <input
                    id="pw-gen-input"
                    type={showPassword ? "text" : "password"}
                    value={password}
                    onChange={(e) => {
                      setPassword(e.target.value);
                      if (error) setError(null);
                    }}
                    placeholder="Enter password to hash"
                    className="wb-input min-w-0 flex-1 font-mono text-sm"
                  />
                  <button
                    type="button"
                    onClick={() => setShowPassword((prev) => !prev)}
                    className="wb-btn-secondary shrink-0"
                  >
                    {showPassword ? "Hide" : "Show"}
                  </button>
                </div>
              </div>
            </div>

            <button type="submit" disabled={loading} className="wb-btn-primary">
              {loading ? "Hashing..." : "Generate Hash"}
            </button>
          </form>
        ) : (
          <form onSubmit={handleVerifySubmit} className="space-y-3" noValidate>
            <div>
              <label
                htmlFor="pw-verify-input"
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Plaintext password
              </label>
              <div className="flex gap-2">
                <input
                  id="pw-verify-input"
                  type={showPassword ? "text" : "password"}
                  value={password}
                  onChange={(e) => {
                    setPassword(e.target.value);
                    if (error) setError(null);
                  }}
                  placeholder="Enter candidate password"
                  className="wb-input min-w-0 flex-1 font-mono text-sm"
                />
                <button
                  type="button"
                  onClick={() => setShowPassword((prev) => !prev)}
                  className="wb-btn-secondary shrink-0"
                >
                  {showPassword ? "Hide" : "Show"}
                </button>
              </div>
            </div>

            <div>
              <label
                htmlFor="pw-verify-hash"
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Stored hash ($2a$/$2b$/$2y$ or $argon2)
              </label>
              <textarea
                id="pw-verify-hash"
                rows={3}
                value={verifyHashInput}
                onChange={(e) => {
                  setVerifyHashInput(e.target.value);
                  if (error) setError(null);
                }}
                placeholder="$argon2id$v=19$m=19456,t=2,p=1$..."
                className="wb-input w-full font-mono text-sm"
              />
            </div>

            <button type="submit" disabled={loading} className="wb-btn-primary">
              {loading ? "Verifying..." : "Verify Match"}
            </button>
          </form>
        )}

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
      </div>

      {mode === "generate" && !hashResult && !loading && (
        <div
          className="wb-panel p-5 text-sm"
          style={{ color: "var(--text-secondary)" }}
        >
          Choose Argon2id or Bcrypt and enter a password to generate a salted hash.
        </div>
      )}

      {mode === "generate" && hashResult && (
        <section aria-label="Generated password hash" className="wb-panel p-4 sm:p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <StatusTag tone="accent" label={hashResult.algorithm.toUpperCase()} />
            <span
              className="font-mono text-xs tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              Computed in {hashResult.elapsed_ms} ms
            </span>
          </div>

          <p
            className="break-all rounded-[4px] border p-3 font-mono text-sm"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            {hashResult.hash}
          </p>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={handleCopyHash}
              className="wb-btn-secondary"
            >
              {copied ? "Copied" : "Copy hash"}
            </button>
            <button
              type="button"
              onClick={handleSendToVerify}
              className="wb-btn-secondary"
            >
              Send to Verify
            </button>
          </div>
        </section>
      )}

      {mode === "verify" && !verifyResult && !loading && (
        <div
          className="wb-panel p-5 text-sm"
          style={{ color: "var(--text-secondary)" }}
        >
          Enter a plaintext password and a stored hash string to check if they match.
        </div>
      )}

      {mode === "verify" && verifyResult && (
        <section aria-label="Password verification result" className="wb-panel p-4 sm:p-5 space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <StatusTag
                tone={verifyResult.matched ? "ok" : "err"}
                label={verifyResult.matched ? "[MATCH]" : "[NO MATCH]"}
              />
              <span
                className="font-mono text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                Detected: {verifyResult.detected_algorithm}
              </span>
            </div>
            <span
              className="font-mono text-xs tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              Checked in {verifyResult.elapsed_ms} ms
            </span>
          </div>
          <p className="text-sm">
            {verifyResult.matched
              ? "The plaintext password matches this hash."
              : "The plaintext password does not match this hash."}
          </p>
        </section>
      )}
    </div>
  );
}
