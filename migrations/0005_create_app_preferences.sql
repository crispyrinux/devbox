CREATE TABLE IF NOT EXISTS app_preferences (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    max_pdf_upload_mb INTEGER NOT NULL DEFAULT 250,
    max_pdf_merge_files INTEGER NOT NULL DEFAULT 20,
    max_image_upload_mb INTEGER NOT NULL DEFAULT 250,
    max_image_batch_files INTEGER NOT NULL DEFAULT 50,
    image_parallel_chunk INTEGER NOT NULL DEFAULT 4,
    updated_at TEXT NOT NULL
);
