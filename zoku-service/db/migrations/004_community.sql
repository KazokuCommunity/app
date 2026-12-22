-- +goose Up
CREATE TABLE support_grants (
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(), account_id uuid NOT NULL REFERENCES accounts,
 starts_at timestamptz NOT NULL DEFAULT now(), ends_at timestamptz, revoked_at timestamptz,
 granted_by uuid NOT NULL REFERENCES accounts, reason text NOT NULL,
 CHECK(ends_at IS NULL OR ends_at>starts_at)
);
CREATE INDEX support_account ON support_grants(account_id) WHERE revoked_at IS NULL;
CREATE TABLE operations (
 singleton boolean PRIMARY KEY DEFAULT true CHECK(singleton),
 revision bigint NOT NULL DEFAULT 1, maintenance_message text NOT NULL DEFAULT ''
);
INSERT INTO operations DEFAULT VALUES;
CREATE TABLE release_notes (
 release_id uuid PRIMARY KEY, summary text NOT NULL, body text NOT NULL,
 published_at timestamptz
);
CREATE TABLE notifications (
 id bigserial PRIMARY KEY, message text NOT NULL, attempts int NOT NULL DEFAULT 0,
 due timestamptz NOT NULL DEFAULT now(), sent_at timestamptz
);
CREATE TABLE publication_history (
 release_id uuid PRIMARY KEY, last_published timestamptz NOT NULL DEFAULT now()
);
INSERT INTO publication_history(release_id) SELECT release_id FROM channels WHERE release_id IS NOT NULL UNION SELECT id FROM packs WHERE stable;
CREATE VIEW catalog AS
 SELECT r.id,'launcher' AS kind,r.version,r.target,r.state,c.release_id IS NOT NULL AS stable
 FROM releases r LEFT JOIN channels c ON r.id=c.release_id
 UNION ALL SELECT id,'modpack',version,'kazoku','ready',stable FROM packs;
CREATE VIEW public_notes AS SELECT c.id AS release_id,c.kind,c.version,c.target,n.published_at,
 'id' AS language,n.summary,n.body FROM release_notes n JOIN catalog c ON c.id=n.release_id
 WHERE c.state='ready' AND n.published_at IS NOT NULL;
-- +goose StatementBegin
CREATE FUNCTION channel_changed() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE rid uuid;
BEGIN
 IF TG_TABLE_NAME='packs' THEN
   IF NEW.stable THEN rid:=NEW.id; END IF;
 ELSE rid:=NEW.release_id;
 END IF;
 UPDATE operations SET revision=revision+1;
 IF rid IS NOT NULL THEN
   INSERT INTO publication_history VALUES(rid,now()) ON CONFLICT(release_id) DO UPDATE SET last_published=now();
   UPDATE release_notes SET published_at=now() WHERE release_id=rid;
   INSERT INTO notifications(message) SELECT 'Rilis '||kind||' '||version||' tersedia untuk '||target FROM catalog WHERE id=rid;
 END IF;
 RETURN NEW;
END $$;
-- +goose StatementEnd
CREATE TRIGGER pack_changed AFTER INSERT OR UPDATE OF stable ON packs FOR EACH ROW EXECUTE FUNCTION channel_changed();
CREATE TRIGGER launcher_changed AFTER UPDATE OF release_id ON channels FOR EACH ROW EXECUTE FUNCTION channel_changed();
-- +goose Down
DROP TRIGGER launcher_changed ON channels;
DROP TRIGGER pack_changed ON packs;
DROP FUNCTION channel_changed();
DROP VIEW public_notes,catalog;
DROP TABLE publication_history,notifications,release_notes,operations,support_grants;
