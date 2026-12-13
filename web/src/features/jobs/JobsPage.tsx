import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  cancelJob,
  clearFinishedJobs,
  createDemoJob,
  fetchJobs,
} from "../../lib/api";
import type { JobRecord, JobStatus } from "../../lib/types";

type StatusFilter = "all" | JobStatus;

const FILTER_OPTIONS: Array<{ id: StatusFilter; label: string }> = [
  { id: "all", label: "All" },
  { id: "queued", label: "Queued" },
  { id: "running", label: "Running" },
  { id: "completed", label: "Completed" },
  { id: "failed", label: "Failed" },
  { id: "cancelled", label: "Cancelled" },
];

function isTerminalStatus(status: JobStatus): boolean {
  return status === "completed" || status === "failed" || status === "cancelled";
}

function statusTagTone(status: JobStatus): "ok" | "err" | "accent" | "neutral" {
  switch (status) {
    case "completed":
      return "ok";
    case "failed":
      return "err";
    case "running":
      return "accent";
    case "queued":
    case "cancelled":
      return "neutral";
  }
}

export function JobsPage() {
  const streamsRef = useRef<Map<string, EventSource>>(new Map());
  const [jobs, setJobs] = useState<JobRecord[]>([]);
  const [filter, setFilter] = useState<StatusFilter>("all");
  const [loading, setLoading] = useState<boolean>(true);
  const [submitting, setSubmitting] = useState<boolean>(false);
  const [clearing, setClearing] = useState<boolean>(false);
  const [cancellingId, setCancellingId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [steps, setSteps] = useState<number>(4);
  const [stepDelayMs, setStepDelayMs] = useState<number>(250);
  const [shouldFail, setShouldFail] = useState<boolean>(false);

  const loadJobs = useCallback(async (nextFilter: StatusFilter) => {
    setLoading(true);
    setError(null);
    try {
      const list = await fetchJobs({
        limit: 50,
        status: nextFilter === "all" ? undefined : nextFilter,
      });
      setJobs(list);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load background jobs.");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadJobs(filter);
  }, [filter, loadJobs]);

  useEffect(() => {
    const activeIds = new Set(
      jobs.filter((job) => !isTerminalStatus(job.status)).map((job) => job.id)
    );

    // Close streams for jobs no longer active.
    for (const [id, source] of streamsRef.current.entries()) {
      if (!activeIds.has(id)) {
        source.close();
        streamsRef.current.delete(id);
      }
    }

    // Open EventSource for newly observed queued/running jobs.
    for (const id of activeIds) {
      if (streamsRef.current.has(id)) continue;

      const source = new EventSource(`/api/jobs/${id}/events`);
      source.addEventListener("progress", (evt: MessageEvent<string>) => {
        try {
          const updated = JSON.parse(evt.data) as JobRecord;
          setJobs((prev) =>
            prev.map((item) => (item.id === updated.id ? updated : item))
          );
          if (isTerminalStatus(updated.status)) {
            source.close();
            streamsRef.current.delete(id);
          }
        } catch {
          // Ignore malformed chunk gracefully.
        }
      });

      source.onerror = () => {
        source.close();
        streamsRef.current.delete(id);
      };

      streamsRef.current.set(id, source);
    }
  }, [jobs]);

  useEffect(() => {
    const currentStreams = streamsRef.current;
    return () => {
      for (const source of currentStreams.values()) {
        source.close();
      }
      currentStreams.clear();
    };
  }, []);

  async function handleEnqueueDemo(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitting(true);
    setError(null);
    try {
      const created = await createDemoJob({
        steps,
        step_delay_ms: stepDelayMs,
        should_fail: shouldFail,
      });
      setJobs((prev) => {
        const withoutDup = prev.filter((item) => item.id !== created.id);
        return [created, ...withoutDup];
      });
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to enqueue job.");
    } finally {
      setSubmitting(false);
    }
  }

  async function handleCancel(id: string) {
    setCancellingId(id);
    setError(null);
    try {
      const updated = await cancelJob(id);
      setJobs((prev) => prev.map((item) => (item.id === id ? updated : item)));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to cancel job.");
    } finally {
      setCancellingId(null);
    }
  }

  async function handleClearFinished() {
    setClearing(true);
    setError(null);
    try {
      await clearFinishedJobs();
      await loadJobs(filter);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to clear history.");
    } finally {
      setClearing(false);
    }
  }

  const visibleJobs =
    filter === "all" ? jobs : jobs.filter((job) => job.status === filter);

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          Async Job Queue
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Tracks long-running background tasks (up to 2 concurrent workers) with live SSE progress updates and cancellation.
        </p>
      </div>

      <form onSubmit={handleEnqueueDemo} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-base font-semibold">Queue Diagnostic Runner</h2>
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              Enqueue a simulated background worker job to test concurrency slots, SSE streaming, cancellation, and artifact downloads.
            </p>
          </div>
          <StatusTag tone="neutral" label="MAX 2 WORKERS" />
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3 items-end">
          <div className="space-y-1.5">
            <label
              htmlFor="demo-job-steps"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Steps (2 to 10)
            </label>
            <input
              id="demo-job-steps"
              type="number"
              min={2}
              max={10}
              value={steps}
              onChange={(e) => {
                const parsed = Number.parseInt(e.target.value, 10);
                setSteps(Number.isFinite(parsed) ? parsed : 4);
              }}
              className="wb-input min-h-[44px] w-full px-3 py-2 font-mono text-sm tabular-nums"
            />
          </div>

          <div className="space-y-1.5">
            <label
              htmlFor="demo-job-delay"
              className="block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Step delay ms (50 to 1000)
            </label>
            <input
              id="demo-job-delay"
              type="number"
              min={50}
              max={1000}
              step={50}
              value={stepDelayMs}
              onChange={(e) => {
                const parsed = Number.parseInt(e.target.value, 10);
                setStepDelayMs(Number.isFinite(parsed) ? parsed : 250);
              }}
              className="wb-input min-h-[44px] w-full px-3 py-2 font-mono text-sm tabular-nums"
            />
          </div>

          <label className="min-h-[44px] flex items-center gap-2.5 rounded-[4px] border px-3 py-2 text-sm cursor-pointer" style={{ backgroundColor: "var(--bg-elevated)", borderColor: "var(--border-default)" }}>
            <input
              type="checkbox"
              checked={shouldFail}
              onChange={(e) => setShouldFail(e.target.checked)}
              className="h-4 w-4"
            />
            <span>Simulate failure on final step</span>
          </label>
        </div>

        <div className="flex justify-end">
          <button
            type="submit"
            disabled={submitting}
            className="wb-btn-primary min-h-[44px] px-4 py-2 text-sm"
          >
            {submitting ? "Enqueuing..." : "Enqueue Test Job"}
          </button>
        </div>
      </form>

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

      <section className="wb-panel p-4 sm:p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Job status filter">
            {FILTER_OPTIONS.map((opt) => {
              const active = filter === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => setFilter(opt.id)}
                  aria-pressed={active}
                  className="min-h-[44px] rounded-[4px] border px-3 py-2 text-xs font-medium cursor-pointer"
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
                  {opt.label}
                </button>
              );
            })}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void loadJobs(filter)}
              disabled={loading}
              className="wb-btn-secondary min-h-[44px] px-3.5 py-2 text-xs"
            >
              {loading ? "Refreshing..." : "Refresh"}
            </button>
            <button
              type="button"
              onClick={() => void handleClearFinished()}
              disabled={clearing}
              className="wb-btn-secondary min-h-[44px] px-3.5 py-2 text-xs"
            >
              {clearing ? "Clearing..." : "Clear Finished"}
            </button>
          </div>
        </div>

        {loading && visibleJobs.length === 0 ? (
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Loading job history...
          </p>
        ) : visibleJobs.length === 0 ? (
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            No jobs found for this filter. Enqueue a diagnostic job above to watch live SSE progress streaming.
          </p>
        ) : (
          <ul className="space-y-3">
            {visibleJobs.map((job) => {
              const terminal = isTerminalStatus(job.status);
              return (
                <li
                  key={job.id}
                  className="rounded-[4px] border p-4 space-y-3"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-default)",
                  }}
                >
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="space-y-1 min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-sm font-semibold">{job.title}</span>
                        <StatusTag
                          tone={statusTagTone(job.status)}
                          label={job.status.toUpperCase()}
                        />
                      </div>
                      <p className="font-mono text-xs break-all" style={{ color: "var(--text-muted)" }}>
                        {job.kind} | {job.id}
                      </p>
                    </div>

                    <div className="flex items-center gap-2">
                      {!terminal && (
                        <button
                          type="button"
                          disabled={cancellingId === job.id}
                          onClick={() => void handleCancel(job.id)}
                          className="wb-btn-secondary min-h-[44px] px-3.5 py-2 text-xs"
                        >
                          {cancellingId === job.id ? "Cancelling..." : "Cancel Job"}
                        </button>
                      )}
                      {job.status === "completed" && job.has_output && (
                        <a
                          href={`/api/jobs/${job.id}/download`}
                          download={job.output_filename ?? "job-output.bin"}
                          className="wb-btn-primary inline-flex min-h-[44px] items-center px-3.5 py-2 text-xs no-underline"
                        >
                          Download {job.output_filename ?? "output"}
                        </a>
                      )}
                    </div>
                  </div>

                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between gap-2 font-mono text-xs tabular-nums">
                      <span style={{ color: "var(--text-secondary)" }}>{job.stage_message}</span>
                      <span>{job.progress_pct}%</span>
                    </div>
                    <div
                      className="h-2 w-full overflow-hidden rounded-[2px] border"
                      style={{
                        backgroundColor: "var(--bg-surface)",
                        borderColor: "var(--border-subtle)",
                      }}
                    >
                      <div
                        className="h-full transition-all duration-150"
                        style={{
                          width: `${Math.min(100, Math.max(0, job.progress_pct))}%`,
                          backgroundColor:
                            job.status === "failed"
                              ? "var(--status-err)"
                              : job.status === "completed"
                                ? "var(--status-ok)"
                                : "var(--accent-primary)",
                        }}
                      />
                    </div>
                  </div>

                  {job.error_message && (
                    <p className="font-mono text-xs" style={{ color: "var(--status-err)" }}>
                      {job.error_message}
                    </p>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </section>
    </div>
  );
}
