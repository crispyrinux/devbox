import { useCallback, useEffect, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import { fetchLocalPorts, killLocalProcess } from "../../lib/api";
import type { PortEntry } from "../../lib/types";

type ProtocolFilter = "all" | "tcp" | "udp";

export function PortInspectorPanel() {
  const [ports, setPorts] = useState<PortEntry[]>([]);
  const [protocol, setProtocol] = useState<ProtocolFilter>("all");
  const [search, setSearch] = useState<string>("");
  const [loading, setLoading] = useState<boolean>(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [pendingKillPid, setPendingKillPid] = useState<number | null>(null);
  const [killingPid, setKillingPid] = useState<number | null>(null);

  const loadPorts = useCallback(
    async (nextProto: ProtocolFilter, nextSearch: string) => {
      setLoading(true);
      setError(null);
      try {
        const list = await fetchLocalPorts({
          protocol: nextProto,
          search: nextSearch.trim() || undefined,
        });
        setPorts(list);
      } catch (err) {
        setError(err instanceof Error ? err.message : "Failed to inspect local ports.");
      } finally {
        setLoading(false);
      }
    },
    []
  );

  useEffect(() => {
    void loadPorts("all", "");
  }, [loadPorts]);

  function handleFilterSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setPendingKillPid(null);
    void loadPorts(protocol, search);
  }

  function handleProtocolChange(nextProto: ProtocolFilter) {
    setProtocol(nextProto);
    setPendingKillPid(null);
    void loadPorts(nextProto, search);
  }

  async function handleConfirmKill(entry: PortEntry) {
    setKillingPid(entry.pid);
    setError(null);
    setNotice(null);
    try {
      const res = await killLocalProcess(entry.pid);
      setNotice(`Terminated process '${res.process_name}' (PID ${res.pid}).`);
      setPendingKillPid(null);
      await loadPorts(protocol, search);
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : `Failed to terminate PID ${entry.pid}.`
      );
    } finally {
      setKillingPid(null);
    }
  }

  return (
    <div className="space-y-4">
      <form onSubmit={handleFilterSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold">Active Local Listening Ports</h2>
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              Inspect TCP/UDP ports on this machine. Critical system processes and DevBox itself are guarded against termination.
            </p>
          </div>
          <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
            {ports.length} {ports.length === 1 ? "entry" : "entries"}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <input
            id="ports-search"
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter port, PID, address, or process name..."
            aria-label="Filter local ports"
            className="wb-input min-h-[44px] flex-1 min-w-[210px] px-3 py-2 text-sm"
          />

          <div className="flex items-center gap-1.5" role="group" aria-label="Protocol filter">
            {(["all", "tcp", "udp"] as ProtocolFilter[]).map((proto) => {
              const active = protocol === proto;
              return (
                <button
                  key={proto}
                  type="button"
                  onClick={() => handleProtocolChange(proto)}
                  aria-pressed={active}
                  className="min-h-[44px] rounded-[4px] border px-3 py-2 font-mono text-xs font-medium uppercase cursor-pointer"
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
                  {proto}
                </button>
              );
            })}
          </div>

          <button
            type="submit"
            disabled={loading}
            className="wb-btn-secondary min-h-[44px] px-4 py-2 text-sm"
          >
            {loading ? "Scanning..." : "Refresh Ports"}
          </button>
        </div>

        {notice && (
          <div
            role="status"
            className="rounded-[4px] border px-3 py-2 text-sm"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--status-ok)",
              color: "var(--status-ok)",
            }}
          >
            {notice}
          </div>
        )}

        {error && (
          <div
            role="alert"
            className="rounded-[4px] border px-3 py-2 text-sm"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--status-err)",
              color: "var(--status-err)",
            }}
          >
            {error}
          </div>
        )}
      </form>

      {loading && ports.length === 0 ? (
        <div className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          Scanning active listening TCP and UDP sockets...
        </div>
      ) : ports.length === 0 ? (
        <div className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          No listening ports matched your filter. Try clearing the search box or switching protocol to ALL.
        </div>
      ) : (
        <section className="wb-panel p-4 sm:p-5">
          <div className="hidden md:block overflow-x-auto">
            <table className="w-full border-collapse text-left text-sm">
              <thead>
                <tr
                  className="border-b text-xs uppercase tracking-wider"
                  style={{
                    borderColor: "var(--border-default)",
                    color: "var(--text-secondary)",
                  }}
                >
                  <th className="py-2 pr-3 font-medium">Port</th>
                  <th className="py-2 pr-3 font-medium">Protocol</th>
                  <th className="py-2 pr-3 font-medium">Address</th>
                  <th className="py-2 pr-3 font-medium">PID</th>
                  <th className="py-2 pr-3 font-medium">Process</th>
                  <th className="py-2 font-medium text-right">Action</th>
                </tr>
              </thead>
              <tbody>
                {ports.map((entry) => {
                  const rowKey = `${entry.protocol}-${entry.local_addr}-${entry.port}-${entry.pid}`;
                  const isConfirming = pendingKillPid === entry.pid;
                  const isKilling = killingPid === entry.pid;
                  return (
                    <tr
                      key={rowKey}
                      className="border-b"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      <td className="py-2.5 pr-3 font-mono text-sm font-semibold tabular-nums">
                        {entry.port}
                      </td>
                      <td className="py-2.5 pr-3 font-mono text-xs">
                        <StatusTag tone="neutral" label={entry.protocol} />
                      </td>
                      <td
                        className="py-2.5 pr-3 font-mono text-xs tabular-nums"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {entry.local_addr}
                      </td>
                      <td className="py-2.5 pr-3 font-mono text-xs tabular-nums">
                        {entry.pid}
                      </td>
                      <td className="py-2.5 pr-3 text-xs">
                        <div className="font-mono font-medium">{entry.process_name}</div>
                        {entry.exe_path && (
                          <div
                            className="font-mono text-[11px] truncate max-w-xs"
                            title={entry.exe_path}
                            style={{ color: "var(--text-muted)" }}
                          >
                            {entry.exe_path}
                          </div>
                        )}
                      </td>
                      <td className="py-2.5 text-right">
                        {entry.is_protected ? (
                          <StatusTag tone="neutral" label="PROTECTED" />
                        ) : isConfirming ? (
                          <div className="inline-flex items-center gap-1.5">
                            <button
                              type="button"
                              disabled={isKilling}
                              onClick={() => handleConfirmKill(entry)}
                              className="min-h-[44px] rounded-[4px] border px-3 py-1.5 text-xs font-semibold cursor-pointer"
                              style={{
                                backgroundColor: "var(--status-err)",
                                borderColor: "var(--status-err)",
                                color: "#FFFFFF",
                              }}
                            >
                              {isKilling ? "Killing..." : "Confirm Kill"}
                            </button>
                            <button
                              type="button"
                              disabled={isKilling}
                              onClick={() => setPendingKillPid(null)}
                              className="wb-btn-secondary min-h-[44px] px-3 py-1.5 text-xs"
                            >
                              Cancel
                            </button>
                          </div>
                        ) : (
                          <button
                            type="button"
                            onClick={() => setPendingKillPid(entry.pid)}
                            className="wb-btn-secondary min-h-[44px] px-3 py-1.5 text-xs"
                          >
                            Kill
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>

          <div className="space-y-2.5 md:hidden">
            {ports.map((entry) => {
              const rowKey = `mobile-${entry.protocol}-${entry.local_addr}-${entry.port}-${entry.pid}`;
              const isConfirming = pendingKillPid === entry.pid;
              const isKilling = killingPid === entry.pid;
              return (
                <div
                  key={rowKey}
                  className="rounded-[4px] border p-3 space-y-2"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-default)",
                  }}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono text-sm font-semibold tabular-nums">
                      Port {entry.port} ({entry.protocol})
                    </span>
                    <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                      PID {entry.pid}
                    </span>
                  </div>
                  <div className="font-mono text-xs break-all">
                    {entry.process_name}
                  </div>
                  <div className="font-mono text-xs break-all" style={{ color: "var(--text-muted)" }}>
                    {entry.local_addr}
                  </div>
                  <div className="flex items-center justify-end gap-2 pt-1">
                    {entry.is_protected ? (
                      <StatusTag tone="neutral" label="PROTECTED" />
                    ) : isConfirming ? (
                      <>
                        <button
                          type="button"
                          disabled={isKilling}
                          onClick={() => handleConfirmKill(entry)}
                          className="min-h-[44px] rounded-[4px] border px-3 py-2 text-xs font-semibold cursor-pointer"
                          style={{
                            backgroundColor: "var(--status-err)",
                            borderColor: "var(--status-err)",
                            color: "#FFFFFF",
                          }}
                        >
                          {isKilling ? "Killing..." : "Confirm Kill"}
                        </button>
                        <button
                          type="button"
                          disabled={isKilling}
                          onClick={() => setPendingKillPid(null)}
                          className="wb-btn-secondary min-h-[44px] px-3 py-2 text-xs"
                        >
                          Cancel
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        onClick={() => setPendingKillPid(entry.pid)}
                        className="wb-btn-secondary min-h-[44px] px-3 py-2 text-xs"
                      >
                        Kill
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}
    </div>
  );
}
