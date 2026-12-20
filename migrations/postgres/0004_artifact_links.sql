-- Allow release artifacts to reference an external URL instead of an uploaded file.
ALTER TABLE release_artifacts ALTER COLUMN file_id DROP NOT NULL;
ALTER TABLE release_artifacts ADD COLUMN external_url TEXT;
ALTER TABLE release_artifacts
    ADD CONSTRAINT release_artifacts_source_check
    CHECK (file_id IS NOT NULL OR external_url IS NOT NULL);
