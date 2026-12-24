-- +goose Up
-- Salinan daftar pemain dari mod zokuLoginSystem. Password pemain tetap di server Minecraft.
CREATE TABLE game_link (
 singleton boolean PRIMARY KEY DEFAULT true CHECK(singleton),
 token_digest bytea CHECK(octet_length(token_digest)=32),
 token_created_at timestamptz, last_sync timestamptz
);
INSERT INTO game_link DEFAULT VALUES;
CREATE TABLE game_players (
 name text PRIMARY KEY, uuid text NOT NULL, online boolean NOT NULL,
 temporary boolean NOT NULL, devices integer NOT NULL,
 first_seen timestamptz NOT NULL, last_seen timestamptz NOT NULL
);
CREATE UNIQUE INDEX game_players_lower ON game_players(lower(name));
-- Hanya hash password sementara, dihapus setelah server Minecraft memasangnya.
CREATE TABLE game_password_resets (
 id uuid PRIMARY KEY, player text NOT NULL UNIQUE,
 salt bytea NOT NULL CHECK(octet_length(salt)=16),
 hash bytea NOT NULL CHECK(octet_length(hash)=32),
 created_at timestamptz NOT NULL DEFAULT now()
);
-- +goose Down
DROP TABLE game_password_resets,game_players,game_link;
