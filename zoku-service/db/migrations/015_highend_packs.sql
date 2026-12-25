-- +goose Up
ALTER TABLE packs DROP CONSTRAINT packs_variant_check, ADD CONSTRAINT packs_variant_check CHECK(variant IN ('minimal','regular','highend'));
ALTER TABLE zip_pack_uploads DROP CONSTRAINT zip_pack_uploads_variant_check, ADD CONSTRAINT zip_pack_uploads_variant_check CHECK(variant IN ('minimal','regular','highend'));
-- +goose Down
-- Skema lama tidak mengenal High End, jadi modpack itu dilepas.
DELETE FROM packs WHERE variant='highend';
DELETE FROM zip_pack_uploads WHERE variant='highend';
ALTER TABLE packs DROP CONSTRAINT packs_variant_check, ADD CONSTRAINT packs_variant_check CHECK(variant IN ('minimal','regular'));
ALTER TABLE zip_pack_uploads DROP CONSTRAINT zip_pack_uploads_variant_check, ADD CONSTRAINT zip_pack_uploads_variant_check CHECK(variant IN ('minimal','regular'));
