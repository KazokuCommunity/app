-- +goose Up
-- Unggahan dikirim bertahap; yang diam terlalu lama dianggap batal.
ALTER TABLE zip_pack_uploads ADD COLUMN touched_at timestamptz NOT NULL DEFAULT now();
-- +goose Down
ALTER TABLE zip_pack_uploads DROP COLUMN touched_at;
