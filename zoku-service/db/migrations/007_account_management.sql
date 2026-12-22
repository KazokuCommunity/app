-- +goose Up
ALTER TABLE local_credentials ADD COLUMN invite_pending boolean NOT NULL DEFAULT false;
ALTER TABLE account_email_tokens DROP CONSTRAINT account_email_tokens_purpose_check;
ALTER TABLE account_email_tokens ADD CONSTRAINT account_email_tokens_purpose_check
 CHECK(purpose IN ('verify','reset','invite','staff-mfa'));
-- +goose Down
ALTER TABLE local_credentials DROP COLUMN invite_pending;
DELETE FROM account_email_tokens WHERE purpose IN ('invite','staff-mfa');
ALTER TABLE account_email_tokens DROP CONSTRAINT account_email_tokens_purpose_check;
ALTER TABLE account_email_tokens ADD CONSTRAINT account_email_tokens_purpose_check
 CHECK(purpose IN ('verify','reset'));
