-- Allow release artifacts to reference an external URL instead of an uploaded file.
CREATE TABLE release_artifacts_v2 (
    id TEXT PRIMARY KEY,
    release_id TEXT NOT NULL REFERENCES releases(id) ON DELETE CASCADE,
    file_id TEXT REFERENCES files(id) ON DELETE RESTRICT,
    external_url TEXT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('installer', 'firmware', 'image', 'archive', 'checksum', 'signature', 'other')),
    size_bytes BIGINT NOT NULL CHECK (size_bytes >= 0),
    sha256 TEXT NOT NULL,
    signature TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    download_count BIGINT NOT NULL DEFAULT 0 CHECK (download_count >= 0),
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    CHECK (file_id IS NOT NULL OR external_url IS NOT NULL)
);
INSERT INTO release_artifacts_v2 (
    id, release_id, file_id, external_url, name, kind, size_bytes, sha256, signature,
    sort_order, download_count, created_at, updated_at
)
SELECT
    id, release_id, file_id, NULL, name, kind, size_bytes, sha256, signature,
    sort_order, download_count, created_at, updated_at
FROM release_artifacts;
DROP TABLE release_artifacts;
ALTER TABLE release_artifacts_v2 RENAME TO release_artifacts;
CREATE INDEX idx_release_artifacts_release_sort ON release_artifacts (release_id, sort_order);
CREATE INDEX idx_release_artifacts_file ON release_artifacts (file_id);
