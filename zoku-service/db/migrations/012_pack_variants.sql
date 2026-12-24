-- +goose Up
-- Modpack punya dua varian. Yang sudah terbit dianggap regular.
ALTER TABLE packs ADD COLUMN variant text NOT NULL DEFAULT 'regular' CHECK(variant IN ('minimal','regular'));
ALTER TABLE packs DROP CONSTRAINT packs_version_key;
ALTER TABLE packs ADD CONSTRAINT packs_variant_version UNIQUE(variant,version);
DROP INDEX single_stable;
CREATE UNIQUE INDEX single_stable ON packs(variant) WHERE stable;
ALTER TABLE zip_pack_uploads ADD COLUMN variant text NOT NULL DEFAULT 'regular' CHECK(variant IN ('minimal','regular'));
DROP INDEX zip_pack_active_version;
CREATE UNIQUE INDEX zip_pack_active_version ON zip_pack_uploads(variant,version) WHERE state <> 'failed';
CREATE OR REPLACE VIEW catalog AS
 SELECT r.id,'launcher' AS kind,r.version,r.target,r.state,c.release_id IS NOT NULL AS stable
 FROM releases r LEFT JOIN channels c ON r.id=c.release_id
 UNION ALL SELECT id,'modpack',version,variant,'ready',stable FROM packs;
-- +goose Down
-- Skema lama hanya mengenal satu varian, jadi modpack minimal dilepas.
DELETE FROM packs WHERE variant='minimal';
DELETE FROM zip_pack_uploads WHERE variant='minimal';
CREATE OR REPLACE VIEW catalog AS
 SELECT r.id,'launcher' AS kind,r.version,r.target,r.state,c.release_id IS NOT NULL AS stable
 FROM releases r LEFT JOIN channels c ON r.id=c.release_id
 UNION ALL SELECT id,'modpack',version,'kazoku','ready',stable FROM packs;
DROP INDEX zip_pack_active_version;
CREATE UNIQUE INDEX zip_pack_active_version ON zip_pack_uploads(version) WHERE state <> 'failed';
DROP INDEX single_stable;
CREATE UNIQUE INDEX single_stable ON packs(stable) WHERE stable;
ALTER TABLE packs DROP CONSTRAINT packs_variant_version;
ALTER TABLE packs ADD CONSTRAINT packs_version_key UNIQUE(version);
ALTER TABLE zip_pack_uploads DROP COLUMN variant;
ALTER TABLE packs DROP COLUMN variant;
