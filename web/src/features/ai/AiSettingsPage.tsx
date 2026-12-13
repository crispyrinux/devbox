import { useCallback, useEffect, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  deleteAiApiKey,
  fetchAiSettings,
  testAiConnection,
  updateAiSettings,
} from "../../lib/api";
import type {
  AiBackendKind,
  AiProviderPreset,
  AiSettingsResponse,
  AiTestResponse,
} from "../../lib/types";

const PRESETS: Record<
  Exclude<AiProviderPreset, "custom">,
  { label: string; baseUrl: string; model: string; keyNote: string }
> = {
  gemini: {
    label: "Gemini API",
    baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai",
    model: "gemini-2.5-flash",
    keyNote: "Google AI Studio API key stored in Windows Credential Manager.",
  },
  openrouter: {
    label: "OpenRouter",
    baseUrl: "https://openrouter.ai/api/v1",
    model: "google/gemini-2.5-flash",
    keyNote: "OpenRouter API key stored in Windows Credential Manager.",
  },
  ollama: {
    label: "Ollama Local",
    baseUrl: "http://127.0.0.1:11434/v1",
    model: "qwen2.5:7b",
    keyNote: "Local loopback endpoint; API key is optional for Ollama.",
  },
};

export function AiSettingsPage() {
  const [settings, setSettings] = useState<AiSettingsResponse | null>(null);
  const [activeBackend, setActiveBackend] = useState<AiBackendKind>("none");
  const [preset, setPreset] = useState<AiProviderPreset>("gemini");
  const [baseUrl, setBaseUrl] = useState<string>(PRESETS.gemini.baseUrl);
  const [model, setModel] = useState<string>(PRESETS.gemini.model);
  const [apiKeyInput, setApiKeyInput] = useState<string>("");

  const [testPrompt, setTestPrompt] = useState<string>("Reply with OK.");
  const [testResult, setTestResult] = useState<AiTestResponse | null>(null);

  const [loading, setLoading] = useState<boolean>(true);
  const [saving, setSaving] = useState<boolean>(false);
  const [deletingKey, setDeletingKey] = useState<boolean>(false);
  const [testing, setTesting] = useState<boolean>(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const syncFromResponse = useCallback((data: AiSettingsResponse) => {
    setSettings(data);
    setActiveBackend(data.active_backend);
    setPreset(data.provider_preset);
    setBaseUrl(data.base_url);
    setModel(data.model);
  }, []);

  const loadSettings = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await fetchAiSettings();
      syncFromResponse(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load AI settings.");
    } finally {
      setLoading(false);
    }
  }, [syncFromResponse]);

  useEffect(() => {
    void loadSettings();
  }, [loadSettings]);

  function handleApplyPreset(nextPreset: AiProviderPreset) {
    setPreset(nextPreset);
    setError(null);
    if (nextPreset !== "custom") {
      setBaseUrl(PRESETS[nextPreset].baseUrl);
      setModel(PRESETS[nextPreset].model);
    }
  }

  async function handleSave(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      const updated = await updateAiSettings({
        active_backend: activeBackend,
        provider_preset: preset,
        base_url: baseUrl.trim(),
        model: model.trim(),
        api_key: apiKeyInput.trim() ? apiKeyInput.trim() : undefined,
      });
      syncFromResponse(updated);
      setApiKeyInput("");
      setNotice("AI layer settings saved cleanly.");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to save AI settings.");
    } finally {
      setSaving(false);
    }
  }

  async function handleDeleteKey() {
    setDeletingKey(true);
    setError(null);
    setNotice(null);
    try {
      const updated = await deleteAiApiKey();
      syncFromResponse(updated);
      setNotice("API key removed from Windows Credential Manager.");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to remove API key.");
    } finally {
      setDeletingKey(false);
    }
  }

  async function handleTestConnection(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setTesting(true);
    setError(null);
    setNotice(null);
    setTestResult(null);
    try {
      const res = await testAiConnection({ prompt: testPrompt.trim() || "Reply with OK." });
      setTestResult(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : "AI connection test failed.");
    } finally {
      setTesting(false);
    }
  }

  const destinationLabel =
    settings?.active_backend === "agy_cli"
      ? "Local Antigravity CLI (agy --print)"
      : settings?.active_backend === "openai_compat"
        ? `${settings.base_url} (${settings.model})`
        : "Disabled (no requests will be sent)";

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          AI Layer Settings
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Configure an opt-in AI provider for upcoming structure-validated document workflows without embedding keys in SQLite.
        </p>
      </div>

      <div
        className="wb-panel p-4 text-sm flex flex-wrap items-center gap-2.5"
        style={{ color: "var(--text-secondary)" }}
      >
        <StatusTag tone="neutral" label="OPT-IN PRIVACY" />
        <span>
          AI is 100% optional. API keys are stored only in Windows Credential Manager and never written to SQLite or returned in raw form.
        </span>
      </div>

      {notice && (
        <div
          role="status"
          className="rounded-[4px] border px-3 py-2.5 text-sm"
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

      {loading ? (
        <div className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          Loading AI settings and probing Antigravity CLI...
        </div>
      ) : (
        <>
          <form onSubmit={handleSave} className="wb-panel p-4 sm:p-5 space-y-5" noValidate>
            <div className="space-y-2">
              <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Active AI backend
              </span>
              <div className="grid grid-cols-1 gap-2.5 md:grid-cols-3" role="group" aria-label="AI backend mode">
                <button
                  type="button"
                  onClick={() => setActiveBackend("none")}
                  aria-pressed={activeBackend === "none"}
                  className="min-h-[44px] rounded-[4px] border px-3.5 py-2.5 text-left cursor-pointer"
                  style={
                    activeBackend === "none"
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
                  <div className="text-sm font-semibold">Disabled</div>
                  <div className="text-xs opacity-85">Offline-only DevBox mode</div>
                </button>

                <button
                  type="button"
                  onClick={() => setActiveBackend("openai_compat")}
                  aria-pressed={activeBackend === "openai_compat"}
                  className="min-h-[44px] rounded-[4px] border px-3.5 py-2.5 text-left cursor-pointer"
                  style={
                    activeBackend === "openai_compat"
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
                  <div className="text-sm font-semibold">OpenAI-Compatible API</div>
                  <div className="text-xs opacity-85">Gemini, OpenRouter, or Ollama</div>
                </button>

                <button
                  type="button"
                  onClick={() => setActiveBackend("agy_cli")}
                  aria-pressed={activeBackend === "agy_cli"}
                  className="min-h-[44px] rounded-[4px] border px-3.5 py-2.5 text-left cursor-pointer"
                  style={
                    activeBackend === "agy_cli"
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
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-semibold">Antigravity CLI (agy)</span>
                    <StatusTag
                      tone={settings?.agy_available ? "ok" : "neutral"}
                      label={settings?.agy_available ? "AVAILABLE" : "NOT FOUND"}
                    />
                  </div>
                  <div className="text-xs opacity-85">Headless official CLI subprocess</div>
                </button>
              </div>
            </div>

            {activeBackend === "openai_compat" && (
              <div className="space-y-4 border-t pt-4" style={{ borderColor: "var(--border-subtle)" }}>
                <div className="space-y-1.5">
                  <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                    Provider preset
                  </span>
                  <div className="flex flex-wrap items-center gap-2">
                    {(["gemini", "openrouter", "ollama", "custom"] as AiProviderPreset[]).map((p) => {
                      const active = preset === p;
                      const label = p === "custom" ? "Custom" : PRESETS[p].label;
                      return (
                        <button
                          key={p}
                          type="button"
                          onClick={() => handleApplyPreset(p)}
                          aria-pressed={active}
                          className="min-h-[44px] rounded-[4px] border px-3.5 py-2 text-xs font-medium cursor-pointer"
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
                          {label}
                        </button>
                      );
                    })}
                  </div>
                  {preset !== "custom" && (
                    <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                      {PRESETS[preset].keyNote}
                    </p>
                  )}
                </div>

                <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                  <div className="space-y-1.5">
                    <label
                      htmlFor="ai-base-url"
                      className="block text-xs font-medium"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      Base URL (HTTPS remote or localhost HTTP)
                    </label>
                    <input
                      id="ai-base-url"
                      type="url"
                      value={baseUrl}
                      onChange={(e) => {
                        setBaseUrl(e.target.value);
                        setPreset("custom");
                      }}
                      className="wb-input min-h-[44px] w-full px-3 py-2 font-mono text-sm"
                    />
                  </div>

                  <div className="space-y-1.5">
                    <label
                      htmlFor="ai-model"
                      className="block text-xs font-medium"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      Model ID
                    </label>
                    <input
                      id="ai-model"
                      type="text"
                      value={model}
                      onChange={(e) => setModel(e.target.value)}
                      className="wb-input min-h-[44px] w-full px-3 py-2 font-mono text-sm"
                    />
                  </div>
                </div>

                <div
                  className="rounded-[4px] border p-3.5 space-y-3"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-default)",
                  }}
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                        Stored API key:
                      </span>
                      {settings?.has_key ? (
                        <>
                          <StatusTag tone="ok" label="KEY STORED" />
                          <span className="font-mono text-xs">{settings.key_preview}</span>
                        </>
                      ) : (
                        <StatusTag tone="neutral" label="NO KEY STORED" />
                      )}
                    </div>

                    {settings?.has_key && (
                      <button
                        type="button"
                        disabled={deletingKey}
                        onClick={() => void handleDeleteKey()}
                        className="wb-btn-secondary min-h-[44px] px-3 py-1.5 text-xs"
                      >
                        {deletingKey ? "Removing..." : "Delete Key"}
                      </button>
                    )}
                  </div>

                  <div className="space-y-1.5">
                    <label
                      htmlFor="ai-api-key"
                      className="block text-xs font-medium"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {settings?.has_key ? "Replace API key (leave blank to keep current)" : "Set API key (optional for Ollama)"}
                    </label>
                    <input
                      id="ai-api-key"
                      type="password"
                      autoComplete="off"
                      placeholder="sk-... or AIza..."
                      value={apiKeyInput}
                      onChange={(e) => setApiKeyInput(e.target.value)}
                      className="wb-input min-h-[44px] w-full px-3 py-2 font-mono text-sm"
                    />
                  </div>
                </div>
              </div>
            )}

            {activeBackend === "agy_cli" && (
              <div className="space-y-3 border-t pt-4" style={{ borderColor: "var(--border-subtle)" }}>
                <div className="space-y-1.5">
                  <label
                    htmlFor="ai-agy-model"
                    className="block text-xs font-medium"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Optional agy model override (leave blank for CLI default)
                  </label>
                  <input
                    id="ai-agy-model"
                    type="text"
                    placeholder="Default model"
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                    className="wb-input min-h-[44px] w-full px-3 py-2 font-mono text-sm"
                  />
                </div>
              </div>
            )}

            <div className="flex justify-end">
              <button
                type="submit"
                disabled={saving}
                className="wb-btn-primary min-h-[44px] px-4 py-2 text-sm"
              >
                {saving ? "Saving..." : "Save AI Settings"}
              </button>
            </div>
          </form>

          <form onSubmit={handleTestConnection} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-base font-semibold">Connection &amp; Prompt Verification</h2>
                <p className="text-xs font-mono" style={{ color: "var(--text-secondary)" }}>
                  Saved destination: {destinationLabel}
                </p>
              </div>
              <button
                type="submit"
                disabled={testing}
                className="wb-btn-secondary min-h-[44px] px-4 py-2 text-sm"
              >
                {testing ? "Testing provider..." : "Test AI Connection"}
              </button>
            </div>

            <div className="space-y-1.5">
              <label
                htmlFor="ai-test-prompt"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Verification prompt
              </label>
              <input
                id="ai-test-prompt"
                type="text"
                value={testPrompt}
                onChange={(e) => setTestPrompt(e.target.value)}
                className="wb-input min-h-[44px] w-full px-3 py-2 text-sm"
              />
            </div>

            {testResult && (
              <div
                className="rounded-[4px] border p-3.5 space-y-2"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--status-ok)",
                }}
              >
                <div className="flex flex-wrap items-center gap-2">
                  <StatusTag tone="ok" label="CONNECTED" />
                  <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                    {testResult.provider} | {testResult.model} | {testResult.latency_ms} ms
                  </span>
                </div>
                <pre className="whitespace-pre-wrap font-mono text-xs" style={{ color: "var(--text-primary)" }}>
                  {testResult.reply}
                </pre>
              </div>
            )}
          </form>
        </>
      )}
    </div>
  );
}
