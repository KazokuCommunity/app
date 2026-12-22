-- +goose Up
CREATE TABLE accounts (
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
 issuer text NOT NULL, subject text NOT NULL, active boolean NOT NULL DEFAULT true,
 UNIQUE(issuer,subject)
);
CREATE TABLE account_roles (
 account_id uuid REFERENCES accounts, role text CHECK(role IN ('admin','release')),
 PRIMARY KEY(account_id,role)
);
CREATE TABLE releases (
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
 target text NOT NULL CHECK(target IN ('linux-x86_64','windows-x86_64')),
 version text NOT NULL, notes text NOT NULL,
 state text NOT NULL DEFAULT 'draft' CHECK(state IN ('draft','validating','ready','withdrawn')),
 created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(target,version), UNIQUE(id,target)
);
CREATE TABLE artifacts (
 id uuid PRIMARY KEY, release_id uuid NOT NULL UNIQUE REFERENCES releases,
 sha256 text NOT NULL CHECK(sha256 ~ '^[0-9a-f]{64}$'),
 size_bytes bigint NOT NULL CHECK(size_bytes>0), signature bytea NOT NULL
);
CREATE TABLE channels (
 id text PRIMARY KEY, target text NOT NULL UNIQUE, release_id uuid,
 revision bigint NOT NULL DEFAULT 0,
 FOREIGN KEY(release_id,target) REFERENCES releases(id,target)
);
INSERT INTO channels(id,target) SELECT t||'-stable',t FROM unnest(ARRAY['linux-x86_64','windows-x86_64']) t;
CREATE TABLE jobs (
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(), release_id uuid NOT NULL REFERENCES releases,
 state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','running','failed','done')),
 created_at timestamptz NOT NULL DEFAULT now(), lease_until timestamptz, attempts integer NOT NULL DEFAULT 0
);
CREATE INDEX pending_jobs ON jobs(state,lease_until,created_at);
CREATE TABLE audit_events (
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, actor text NOT NULL, action text NOT NULL,
 target text NOT NULL, request_id text NOT NULL, reason text NOT NULL DEFAULT '', created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE request_results (
 actor text, route text, key text, digest text NOT NULL, status integer NOT NULL, result jsonb NOT NULL,
 PRIMARY KEY(actor,route,key)
);
-- +goose Down
DROP TABLE request_results,audit_events,jobs,channels,artifacts,releases,account_roles,accounts;
