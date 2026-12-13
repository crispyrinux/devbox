CREATE TABLE IF NOT EXISTS discovery_items (
    id TEXT PRIMARY KEY NOT NULL,
    url TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('repo', 'skill', 'tool', 'article', 'video')),
    status TEXT NOT NULL DEFAULT 'inbox' CHECK (status IN ('inbox', 'trying', 'useful', 'archived')),
    source_host TEXT NOT NULL,
    github_owner TEXT,
    github_repo TEXT,
    description TEXT NOT NULL DEFAULT '',
    language TEXT,
    stars INTEGER,
    tags_json TEXT NOT NULL DEFAULT '[]',
    tags_text TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    enrichment_status TEXT NOT NULL DEFAULT 'none' CHECK (enrichment_status IN ('none', 'ok', 'failed')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_discovery_items_status ON discovery_items(status);
CREATE INDEX IF NOT EXISTS idx_discovery_items_category ON discovery_items(category);
CREATE INDEX IF NOT EXISTS idx_discovery_items_created_at ON discovery_items(created_at DESC);

CREATE VIRTUAL TABLE IF NOT EXISTS discovery_items_fts USING fts5(
    title,
    url,
    description,
    tags_text,
    notes,
    content='discovery_items',
    content_rowid='rowid'
);

CREATE TRIGGER IF NOT EXISTS discovery_items_ai AFTER INSERT ON discovery_items BEGIN
    INSERT INTO discovery_items_fts(rowid, title, url, description, tags_text, notes)
    VALUES (new.rowid, new.title, new.url, new.description, new.tags_text, new.notes);
END;

CREATE TRIGGER IF NOT EXISTS discovery_items_ad AFTER DELETE ON discovery_items BEGIN
    INSERT INTO discovery_items_fts(discovery_items_fts, rowid, title, url, description, tags_text, notes)
    VALUES ('delete', old.rowid, old.title, old.url, old.description, old.tags_text, old.notes);
END;

CREATE TRIGGER IF NOT EXISTS discovery_items_au AFTER UPDATE ON discovery_items BEGIN
    INSERT INTO discovery_items_fts(discovery_items_fts, rowid, title, url, description, tags_text, notes)
    VALUES ('delete', old.rowid, old.title, old.url, old.description, old.tags_text, old.notes);
    INSERT INTO discovery_items_fts(rowid, title, url, description, tags_text, notes)
    VALUES (new.rowid, new.title, new.url, new.description, new.tags_text, new.notes);
END;
