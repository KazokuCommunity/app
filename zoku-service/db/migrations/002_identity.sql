-- +goose Up
ALTER TABLE accounts ADD COLUMN display_name text NOT NULL DEFAULT 'Pemain',
 ADD COLUMN revision bigint NOT NULL DEFAULT 1;
ALTER TABLE account_roles DROP CONSTRAINT account_roles_role_check,
 ADD CONSTRAINT account_roles_role_check CHECK(role IN ('admin','release','moderator','operator'));
CREATE TABLE web_sessions (
 digest bytea PRIMARY KEY, account_id uuid NOT NULL REFERENCES accounts,
 host text NOT NULL, csrf text NOT NULL, authenticated_at timestamptz,
 expires_at timestamptz NOT NULL
);
CREATE INDEX session_account ON web_sessions(account_id);
CREATE INDEX session_expiry ON web_sessions(expires_at);
CREATE TABLE login_flows (
 digest bytea PRIMARY KEY, host text NOT NULL, state text UNIQUE NOT NULL,
 nonce text NOT NULL, verifier text NOT NULL, expires_at timestamptz NOT NULL
);
CREATE INDEX flow_expiry ON login_flows(expires_at);
CREATE TABLE members (
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(), name text NOT NULL,
 game_uuid uuid UNIQUE, reference text NOT NULL, status text NOT NULL DEFAULT 'pending'
 CHECK(status IN ('pending','active','suspended')), revision bigint NOT NULL DEFAULT 1,
 updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX unique_member_name ON members(lower(name));
CREATE INDEX audit_target ON audit_events(target,id DESC);
-- +goose Down
DROP TABLE members, login_flows, web_sessions;
DROP INDEX audit_target;
ALTER TABLE account_roles DROP CONSTRAINT account_roles_role_check,
 ADD CONSTRAINT account_roles_role_check CHECK(role IN ('admin','release'));
ALTER TABLE accounts DROP COLUMN revision, DROP COLUMN display_name;
