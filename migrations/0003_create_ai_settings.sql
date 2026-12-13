CREATE TABLE IF NOT EXISTS ai_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    active_backend TEXT NOT NULL DEFAULT 'none' CHECK (active_backend IN ('none', 'openai_compat', 'agy_cli')),
    provider_preset TEXT NOT NULL DEFAULT 'gemini',
    base_url TEXT NOT NULL DEFAULT 'https://generativelanguage.googleapis.com/v1beta/openai',
    model TEXT NOT NULL DEFAULT 'gemini-2.5-flash',
    updated_at TEXT NOT NULL
);
