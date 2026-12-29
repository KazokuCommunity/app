-- +goose Up
CREATE TABLE passkeys (
 id bytea PRIMARY KEY,
 account_id uuid NOT NULL REFERENCES local_credentials(account_id) ON DELETE CASCADE,
 name text NOT NULL,
 credential jsonb NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),
 last_used_at timestamptz
);
CREATE INDEX passkeys_account ON passkeys(account_id);
-- Tantangan sekali pakai; account_id kosong berarti untuk masuk.
CREATE TABLE passkey_challenges (
 digest bytea PRIMARY KEY CHECK(octet_length(digest)=32),
 account_id uuid REFERENCES local_credentials(account_id) ON DELETE CASCADE,
 session jsonb NOT NULL,
 expires_at timestamptz NOT NULL
);
CREATE INDEX passkey_challenges_expiry ON passkey_challenges(expires_at);
CREATE INDEX passkey_challenges_account ON passkey_challenges(account_id);
-- +goose Down
DROP TABLE passkey_challenges,passkeys;
