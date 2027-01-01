-- +goose Up
ALTER TABLE zip_pack_uploads ADD COLUMN store_in_s3 boolean NOT NULL DEFAULT false;
-- +goose Down
ALTER TABLE zip_pack_uploads DROP COLUMN store_in_s3;
