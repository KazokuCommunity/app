-- +goose Up
ALTER TABLE zip_pack_uploads DROP CONSTRAINT zip_pack_uploads_size_bytes_check,
 ADD CONSTRAINT zip_pack_uploads_size_bytes_check CHECK (size_bytes BETWEEN 1 AND 1073741824);

-- +goose Down
ALTER TABLE zip_pack_uploads DROP CONSTRAINT zip_pack_uploads_size_bytes_check,
 ADD CONSTRAINT zip_pack_uploads_size_bytes_check CHECK (size_bytes BETWEEN 1 AND 536870912);
