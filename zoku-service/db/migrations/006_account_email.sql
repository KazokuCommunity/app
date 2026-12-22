-- +goose Up
ALTER TABLE local_credentials ADD COLUMN email text, ADD COLUMN email_verified_at timestamptz;
ALTER TABLE local_credentials ADD CONSTRAINT verified_email_required CHECK(email_verified_at IS NULL OR email IS NOT NULL);
CREATE UNIQUE INDEX local_credentials_verified_email ON local_credentials(email) WHERE email_verified_at IS NOT NULL;
CREATE TABLE account_email_tokens (
 digest bytea PRIMARY KEY CHECK(octet_length(digest)=32),
 account_id uuid NOT NULL REFERENCES local_credentials(account_id) ON DELETE CASCADE,
 purpose text NOT NULL CHECK(purpose IN ('verify','reset')),
 email text NOT NULL,
 expires_at timestamptz NOT NULL
);
CREATE INDEX email_tokens_account ON account_email_tokens(account_id,purpose);
CREATE INDEX email_tokens_expiry ON account_email_tokens(expires_at);
-- +goose Down
DROP TABLE account_email_tokens;
DROP INDEX local_credentials_verified_email;
ALTER TABLE local_credentials DROP CONSTRAINT verified_email_required, DROP COLUMN email_verified_at, DROP COLUMN email;
