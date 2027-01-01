-- +goose Up
ALTER TABLE releases DROP CONSTRAINT releases_target_check,
 ADD CONSTRAINT releases_target_check CHECK (target IN ('linux-x86_64', 'windows-x86_64', 'linux-deb-x86_64'));
INSERT INTO channels(id, target) VALUES ('linux-deb-x86_64-stable', 'linux-deb-x86_64');

-- +goose Down
DELETE FROM channels WHERE id = 'linux-deb-x86_64-stable';
ALTER TABLE releases DROP CONSTRAINT releases_target_check,
 ADD CONSTRAINT releases_target_check CHECK (target IN ('linux-x86_64', 'windows-x86_64'));
