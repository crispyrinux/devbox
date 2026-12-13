import { useState, type FormEvent } from "react";
import { generateIds } from "../../lib/api";
import type { GenerateIdsResponse, IdKind } from "../../lib/types";

const ID_KINDS: Array<{ value: IdKind; label: string; hint: string }> = [
  { value: "uuid_v4", label: "UUID v4", hint: "Random 128-bit RFC 4122 identifier" },
  {
    value: "uuid_v7",
    label: "UUID v7",
    hint: "Timestamp-ordered identifier suited for DB indexes",
  },
  { value: "ulid", label: "ULID", hint: "26-char Crockford Base32 sortable identifier" },
  { value: "nano_id", label: "NanoID", hint: "URL-safe compact random string" },
];

export function IdGeneratorPanel() {
  const [kind, setKind] = useState<IdKind>("uuid_v7");
  const [countRaw, setCountRaw] = useState("5");
  const [lengthRaw, setLengthRaw] = useState("21");
  const [result, setResult] = useState<GenerateIdsResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const activeHint = ID_KINDS.find((item) => item.value === kind)?.hint ?? "";

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const count = Number.parseInt(countRaw, 10);
    const length = Number.parseInt(lengthRaw, 10);

    if (Number.isNaN(count) || count < 1 || count > 100) {
      setError("Count must be a number between 1 and 100.");
      return;
    }
    if (
      kind === "nano_id" &&
      (Number.isNaN(length) || length < 4 || length > 128)
    ) {
      setError("NanoID length must be between 4 and 128.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = await generateIds({
        kind,
        count,
        length: kind === "nano_id" ? length : undefined,
      });
      setResult(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to generate IDs.");
    } finally {
      setLoading(false);
    }
  }

  async function handleCopy(key: string, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedId(key);
      window.setTimeout(() => {
        setCopiedId((curr) => (curr === key ? null : curr));
      }, 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  return (
    <div className="space-y-5">
      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4">
        <div>
          <h2 className="text-base font-semibold">ID Generator</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Generate batches of UUID v4, UUID v7, ULID, or NanoID values for database seeds and tests.
          </p>
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
          <div className="md:col-span-4">
            <label
              htmlFor="id-kind"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Identifier format
            </label>
            <select
              id="id-kind"
              value={kind}
              onChange={(e) => setKind(e.target.value as IdKind)}
              className="wb-input w-full"
            >
              {ID_KINDS.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
          </div>

          <div className="md:col-span-3">
            <label
              htmlFor="id-count"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Count (1 to 100)
            </label>
            <input
              id="id-count"
              type="number"
              min={1}
              max={100}
              value={countRaw}
              onChange={(e) => setCountRaw(e.target.value)}
              className="wb-input w-full font-mono tabular-nums"
            />
          </div>

          {kind === "nano_id" && (
            <div className="md:col-span-2">
              <label
                htmlFor="id-length"
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Length (4 to 128)
              </label>
              <input
                id="id-length"
                type="number"
                min={4}
                max={128}
                value={lengthRaw}
                onChange={(e) => setLengthRaw(e.target.value)}
                className="wb-input w-full font-mono tabular-nums"
              />
            </div>
          )}

          <div
            className={`flex items-end ${
              kind === "nano_id" ? "md:col-span-3" : "md:col-span-5"
            }`}
          >
            <button type="submit" disabled={loading} className="wb-btn-primary w-full">
              {loading ? "Generating..." : "Generate IDs"}
            </button>
          </div>
        </div>

        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
          {activeHint}
        </p>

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
          Pick a format and count, then press Generate IDs.
        </div>
      )}

      {result && (
        <section aria-label="Generated IDs" className="wb-panel p-4 sm:p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="font-mono text-xs tabular-nums">
              Generated {result.count} identifiers ({result.kind})
            </span>
            <button
              type="button"
              onClick={() => handleCopy("all", result.ids.join("\n"))}
              className="wb-btn-secondary text-xs"
            >
              {copiedId === "all" ? "Copied all" : "Copy all"}
            </button>
          </div>

          <ul className="space-y-2">
            {result.ids.map((id, index) => (
              <li
                key={`${id}-${index}`}
                className="flex flex-wrap items-center justify-between gap-2 rounded-[4px] border px-3 py-2"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <code className="break-all font-mono text-sm tabular-nums">
                  {id}
                </code>
                <button
                  type="button"
                  onClick={() => handleCopy(`item-${index}`, id)}
                  className="wb-btn-secondary text-xs"
                >
                  {copiedId === `item-${index}` ? "Copied" : "Copy"}
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
