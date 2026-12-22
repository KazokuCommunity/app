-- +goose Up
CREATE TABLE account_login_challenges (
 digest bytea PRIMARY KEY CHECK(octet_length(digest)=32),
 proof bytea NOT NULL CHECK(octet_length(proof)=32),
 account_id uuid NOT NULL REFERENCES local_credentials(account_id) ON DELETE CASCADE,
 device_digest bytea REFERENCES device_requests(digest) ON DELETE CASCADE,
 expires_at timestamptz NOT NULL
);
CREATE INDEX account_login_challenges_expiry ON account_login_challenges(expires_at);
CREATE INDEX account_login_challenges_account ON account_login_challenges(account_id);

-- +goose Down
DROP TABLE account_login_challenges;
