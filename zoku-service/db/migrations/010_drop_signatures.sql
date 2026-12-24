-- +goose Up
-- Tanda tangan digital dibuang; keutuhan unduhan diperiksa dengan SHA-256.
ALTER TABLE packs DROP COLUMN signature;
ALTER TABLE artifacts DROP COLUMN signature;
-- +goose Down
ALTER TABLE artifacts ADD COLUMN signature bytea NOT NULL DEFAULT '';
ALTER TABLE packs ADD COLUMN signature bytea NOT NULL DEFAULT '';
