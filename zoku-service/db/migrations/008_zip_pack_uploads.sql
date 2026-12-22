-- +goose Up
CREATE TABLE zip_pack_uploads (
 id uuid PRIMARY KEY,
 version text NOT NULL,
 actor uuid NOT NULL REFERENCES accounts,
 size_bytes bigint NOT NULL CHECK(size_bytes BETWEEN 1 AND 536870912),
 state text NOT NULL CHECK(state IN ('uploading','pending','ready','failed')),
 detail text NOT NULL DEFAULT '',
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX zip_pack_active_version ON zip_pack_uploads(version) WHERE state <> 'failed';
-- +goose Down
DROP TABLE zip_pack_uploads;
