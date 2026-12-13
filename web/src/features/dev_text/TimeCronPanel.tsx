import { useState, type FormEvent } from "react";
import { convertTimestamp, explainCron } from "../../lib/api";
import type { CronExplainResponse, TimeConvertResponse } from "../../lib/types";

const TIMEZONES = [
  "Asia/Jakarta",
  "Asia/Makassar",
  "Asia/Jayapura",
  "UTC",
  "Asia/Singapore",
  "Asia/Tokyo",
  "Europe/London",
  "America/New_York",
];

export function TimeCronPanel() {
  const [timeInput, setTimeInput] = useState("");
  const [timeZone, setTimeZone] = useState("Asia/Jakarta");
  const [timeResult, setTimeResult] = useState<TimeConvertResponse | null>(null);
  const [timeLoading, setTimeLoading] = useState(false);
  const [timeError, setTimeError] = useState<string | null>(null);

  const [cronExpr, setCronExpr] = useState("0 2 * * 1-5");
  const [cronTz, setCronTz] = useState("Asia/Jakarta");
  const [cronCount, setCronCount] = useState("5");
  const [cronResult, setCronResult] = useState<CronExplainResponse | null>(null);
  const [cronLoading, setCronLoading] = useState(false);
  const [cronError, setCronError] = useState<string | null>(null);

  async function runTimestampConvert(rawInput?: string) {
    setTimeLoading(true);
    setTimeError(null);
    try {
      const data = await convertTimestamp({
        input: rawInput !== undefined ? rawInput : timeInput.trim() || undefined,
        timezone: timeZone,
      });
      setTimeResult(data);
    } catch (err) {
      setTimeError(
        err instanceof Error ? err.message : "Timestamp conversion failed."
      );
      setTimeResult(null);
    } finally {
      setTimeLoading(false);
    }
  }

  function handleTimeSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void runTimestampConvert();
  }

  async function handleCronSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!cronExpr.trim()) {
      setCronError("Enter a 5-field cron expression.");
      return;
    }

    const count = Number.parseInt(cronCount, 10);
    if (Number.isNaN(count) || count < 1 || count > 20) {
      setCronError("Next runs count must be between 1 and 20.");
      return;
    }

    setCronLoading(true);
    setCronError(null);
    try {
      const data = await explainCron({
        expression: cronExpr.trim(),
        timezone: cronTz,
        count,
      });
      setCronResult(data);
    } catch (err) {
      setCronError(
        err instanceof Error ? err.message : "Cron evaluation failed."
      );
      setCronResult(null);
    } finally {
      setCronLoading(false);
    }
  }

  return (
    <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
      <section aria-labelledby="time-heading" className="wb-panel p-4 sm:p-5 space-y-4">
        <div>
          <h2 id="time-heading" className="text-base font-semibold">
            Timestamp Converter
          </h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Convert Unix seconds/ms, RFC 3339, or local datetime strings across timezones.
          </p>
        </div>

        <form onSubmit={handleTimeSubmit} className="space-y-3" noValidate>
          <div>
            <label
              htmlFor="time-input"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Timestamp or date (blank = current time)
            </label>
            <input
              id="time-input"
              type="text"
              value={timeInput}
              onChange={(e) => {
                setTimeInput(e.target.value);
                if (timeError) setTimeError(null);
              }}
              placeholder="1765596000 or 2026-12-13 15:00:00"
              className="wb-input w-full font-mono text-sm"
            />
          </div>

          <div>
            <label
              htmlFor="time-tz"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Target timezone
            </label>
            <select
              id="time-tz"
              value={timeZone}
              onChange={(e) => setTimeZone(e.target.value)}
              className="wb-input w-full font-mono text-sm"
            >
              {TIMEZONES.map((tz) => (
                <option key={tz} value={tz}>
                  {tz}
                </option>
              ))}
            </select>
          </div>

          <div className="flex flex-wrap gap-2">
            <button
              type="submit"
              disabled={timeLoading}
              className="wb-btn-primary"
            >
              {timeLoading ? "Converting..." : "Convert Time"}
            </button>
            <button
              type="button"
              disabled={timeLoading}
              onClick={() => {
                setTimeInput("");
                void runTimestampConvert("");
              }}
              className="wb-btn-secondary"
            >
              Use Now
            </button>
          </div>
        </form>

        {timeError && (
          <div
            role="alert"
            className="rounded-[4px] border px-3 py-2 text-sm"
            style={{
              borderColor: "var(--status-err)",
              color: "var(--status-err)",
              backgroundColor: "var(--bg-elevated)",
            }}
          >
            {timeError}
          </div>
        )}

        {!timeResult && !timeLoading && (
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Enter a Unix epoch or press Use Now to inspect local and UTC conversions.
          </p>
        )}

        {timeResult && (
          <dl
            className="space-y-2 rounded-[4px] border p-3.5 text-sm"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex flex-wrap justify-between gap-2">
              <dt style={{ color: "var(--text-secondary)" }}>Local ({timeResult.timezone})</dt>
              <dd className="font-mono text-xs tabular-nums">{timeResult.local_formatted}</dd>
            </div>
            <div className="flex flex-wrap justify-between gap-2">
              <dt style={{ color: "var(--text-secondary)" }}>UTC (RFC 3339)</dt>
              <dd className="font-mono text-xs tabular-nums">{timeResult.utc_rfc3339}</dd>
            </div>
            <div className="flex flex-wrap justify-between gap-2">
              <dt style={{ color: "var(--text-secondary)" }}>Unix seconds</dt>
              <dd className="font-mono text-xs tabular-nums">{timeResult.unix_seconds}</dd>
            </div>
            <div className="flex flex-wrap justify-between gap-2">
              <dt style={{ color: "var(--text-secondary)" }}>Unix millis</dt>
              <dd className="font-mono text-xs tabular-nums">{timeResult.unix_millis}</dd>
            </div>
            <div className="flex flex-wrap justify-between gap-2">
              <dt style={{ color: "var(--text-secondary)" }}>Relative</dt>
              <dd className="font-mono text-xs tabular-nums">{timeResult.relative}</dd>
            </div>
          </dl>
        )}
      </section>

      <section aria-labelledby="cron-heading" className="wb-panel p-4 sm:p-5 space-y-4">
        <div>
          <h2 id="cron-heading" className="text-base font-semibold">
            Cron Expression Explainer
          </h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Translate 5-field cron schedules and preview upcoming local and UTC runs.
          </p>
        </div>

        <form onSubmit={handleCronSubmit} className="space-y-3" noValidate>
          <div>
            <label
              htmlFor="cron-expr"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              5-field cron expression
            </label>
            <input
              id="cron-expr"
              type="text"
              value={cronExpr}
              onChange={(e) => {
                setCronExpr(e.target.value);
                if (cronError) setCronError(null);
              }}
              placeholder="0 2 * * 1-5"
              className="wb-input w-full font-mono text-sm"
            />
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label
                htmlFor="cron-tz"
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Schedule timezone
              </label>
              <select
                id="cron-tz"
                value={cronTz}
                onChange={(e) => setCronTz(e.target.value)}
                className="wb-input w-full font-mono text-sm"
              >
                {TIMEZONES.map((tz) => (
                  <option key={tz} value={tz}>
                    {tz}
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="cron-count"
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Next runs (1 to 20)
              </label>
              <input
                id="cron-count"
                type="number"
                min={1}
                max={20}
                value={cronCount}
                onChange={(e) => setCronCount(e.target.value)}
                className="wb-input w-full font-mono tabular-nums"
              />
            </div>
          </div>

          <button
            type="submit"
            disabled={cronLoading}
            className="wb-btn-primary"
          >
            {cronLoading ? "Calculating..." : "Explain Cron"}
          </button>
        </form>

        {cronError && (
          <div
            role="alert"
            className="rounded-[4px] border px-3 py-2 text-sm"
            style={{
              borderColor: "var(--status-err)",
              color: "var(--status-err)",
              backgroundColor: "var(--bg-elevated)",
            }}
          >
            {cronError}
          </div>
        )}

        {!cronResult && !cronLoading && (
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Press Explain Cron to check the schedule description and next occurrences.
          </p>
        )}

        {cronResult && (
          <div className="space-y-3">
            <div
              className="rounded-[4px] border p-3 text-sm font-medium"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--accent-primary)",
              }}
            >
              {cronResult.description}
            </div>

            <ul className="space-y-1.5">
              {cronResult.next_runs.map((run, idx) => (
                <li
                  key={idx}
                  className="flex flex-wrap justify-between gap-2 rounded-[4px] border px-3 py-2 font-mono text-xs tabular-nums"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <span>{run.local}</span>
                  <span style={{ color: "var(--text-secondary)" }}>
                    UTC: {run.utc}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        )}
      </section>
    </div>
  );
}
