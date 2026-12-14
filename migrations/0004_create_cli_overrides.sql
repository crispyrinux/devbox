CREATE TABLE IF NOT EXISTS cli_overrides (
    tool_key TEXT PRIMARY KEY,
    custom_path TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
