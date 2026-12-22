-- +goose Up
CREATE TABLE packs(
 id uuid PRIMARY KEY, version text NOT NULL UNIQUE,
 payload bytea NOT NULL, signature bytea NOT NULL,
 stable boolean NOT NULL DEFAULT false
);
CREATE UNIQUE INDEX single_stable ON packs(stable) WHERE stable;
CREATE TABLE server_access(
 server_id text PRIMARY KEY CHECK(server_id='kazoku'), revision bigint NOT NULL DEFAULT 0
);
INSERT INTO server_access(server_id) VALUES('kazoku');
CREATE TABLE whitelist(
 member_id uuid PRIMARY KEY REFERENCES members
);
-- +goose Down
DROP TABLE whitelist, server_access, packs;
