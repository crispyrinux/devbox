import { StatusTag } from "../../components/StatusTag";
import type { CliProbeResult } from "../../lib/types";

interface CliStatusTableProps {
  clis: CliProbeResult[];
}

export function CliStatusTable({ clis }: CliStatusTableProps) {
  return (
    <section aria-labelledby="cli-heading" className="wb-panel p-4 sm:p-5 space-y-3">
      <div>
        <h2 id="cli-heading" className="text-base font-semibold">
          Local CLI Binaries
        </h2>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Detected on PATH using safe direct process execution. Missing binaries remain disabled until installed.
        </p>
      </div>

      {/* Stacked cards on small screens to prevent horizontal overflow */}
      <div className="space-y-2 md:hidden">
        {clis.map((cli) => (
          <div
            key={cli.binary}
            className="rounded-[4px] border p-3 space-y-1.5"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="font-semibold">
                {cli.name}{" "}
                <span
                  className="font-mono text-xs font-normal"
                  style={{ color: "var(--text-secondary)" }}
                >
                  ({cli.binary})
                </span>
              </span>
              <StatusTag
                tone={cli.available ? "ok" : "neutral"}
                label={cli.available ? "[OK] Available" : "[MISSING]"}
              />
            </div>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              {cli.role}
            </p>
            {cli.version && (
              <p
                className="break-all font-mono text-xs"
                style={{ color: "var(--text-primary)" }}
              >
                {cli.version}
              </p>
            )}
          </div>
        ))}
      </div>

      {/* Structured table on tablet/desktop */}
      <div className="hidden md:block">
        <table className="w-full border-collapse text-left text-sm">
          <thead>
            <tr
              className="border-b text-xs uppercase tracking-wider"
              style={{
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              <th className="py-2 pr-4 font-medium">Tool</th>
              <th className="py-2 pr-4 font-medium">Status</th>
              <th className="py-2 pr-4 font-medium">Detected Version</th>
              <th className="py-2 font-medium">Role in DevBox</th>
            </tr>
          </thead>
          <tbody>
            {clis.map((cli) => (
              <tr
                key={cli.binary}
                className="border-b last:border-b-0"
                style={{ borderColor: "var(--border-subtle)" }}
              >
                <td className="py-3 pr-4 align-top">
                  <div className="font-medium">{cli.name}</div>
                  <div
                    className="font-mono text-xs"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {cli.binary}
                  </div>
                </td>
                <td className="py-3 pr-4 align-top whitespace-nowrap">
                  <StatusTag
                    tone={cli.available ? "ok" : "neutral"}
                    label={cli.available ? "[OK] Available" : "[MISSING]"}
                  />
                </td>
                <td className="py-3 pr-4 align-top font-mono text-xs break-all max-w-xs">
                  {cli.version ?? "Not installed"}
                </td>
                <td
                  className="py-3 align-top text-xs"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {cli.role}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
