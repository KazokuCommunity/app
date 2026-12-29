-- +goose Up
-- Catatan rilis modpack diisi saat mengunggah, seperti rilis launcher.
ALTER TABLE zip_pack_uploads ADD COLUMN summary text NOT NULL DEFAULT '', ADD COLUMN body text NOT NULL DEFAULT '';
-- +goose Down
ALTER TABLE zip_pack_uploads DROP COLUMN body, DROP COLUMN summary;
