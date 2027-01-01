-- +goose Up
ALTER TABLE operations ADD COLUMN s3_uploads_enabled boolean NOT NULL DEFAULT true;
-- +goose Down
ALTER TABLE operations DROP COLUMN s3_uploads_enabled;
