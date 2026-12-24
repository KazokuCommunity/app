-- +goose Up
-- Diisi admin dari Panel; kosong berarti memakai variabel lingkungan API.
ALTER TABLE operations
 ADD COLUMN game_status_addr text NOT NULL DEFAULT '',
 ADD COLUMN discord_invite text NOT NULL DEFAULT '';
-- +goose Down
ALTER TABLE operations DROP COLUMN game_status_addr, DROP COLUMN discord_invite;
