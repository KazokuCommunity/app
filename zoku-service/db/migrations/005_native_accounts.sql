-- +goose Up
CREATE TABLE local_credentials (
 account_id uuid PRIMARY KEY REFERENCES accounts ON DELETE CASCADE,
 username text UNIQUE NOT NULL,
 salt bytea NOT NULL CHECK(octet_length(salt)=16),
 password_hash bytea NOT NULL CHECK(octet_length(password_hash)=32),
 totp_key bytea,
 last_totp_step bigint NOT NULL DEFAULT -1
);
CREATE TABLE native_sessions (
 digest bytea PRIMARY KEY,
 account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
 audience text NOT NULL CHECK(audience IN ('launcher','cli')),
 authenticated_at timestamptz,
 expires_at timestamptz NOT NULL
);
CREATE INDEX native_sessions_expiry ON native_sessions(expires_at);
CREATE TABLE device_requests (
 digest bytea PRIMARY KEY, user_code text UNIQUE NOT NULL,
 audience text NOT NULL CHECK(audience IN ('launcher','cli')),
 account_id uuid REFERENCES accounts ON DELETE CASCADE,
 authenticated_at timestamptz,
 expires_at timestamptz NOT NULL
);
CREATE INDEX device_requests_expiry ON device_requests(expires_at);
CREATE TABLE auth_limits (
 scope text NOT NULL, window_start timestamptz NOT NULL, hits integer NOT NULL,
 PRIMARY KEY(scope,window_start)
);
CREATE INDEX auth_limits_expiry ON auth_limits(window_start);
-- +goose Down
DROP TABLE auth_limits,device_requests,native_sessions,local_credentials;
