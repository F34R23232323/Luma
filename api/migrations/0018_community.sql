ALTER TABLE images ADD COLUMN comments_enabled boolean NOT NULL DEFAULT false;
ALTER TABLE images ADD COLUMN explore boolean NOT NULL DEFAULT false;
CREATE INDEX images_explore ON images(created_at DESC) WHERE explore AND visibility='public' AND deleted_at IS NULL AND NOT moderation_blocked;
CREATE TABLE comments (
 id uuid PRIMARY KEY, image_id text NOT NULL REFERENCES images ON DELETE CASCADE,
 author_id uuid REFERENCES users ON DELETE SET NULL, body text NOT NULL CHECK(length(body) BETWEEN 1 AND 2000),
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX comments_image ON comments(image_id,created_at);
CREATE TABLE upload_requests (
 id uuid PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 folder_id uuid REFERENCES folders ON DELETE CASCADE, title text NOT NULL, description text NOT NULL DEFAULT '',
 key_hash text NOT NULL UNIQUE, key_cipher text NOT NULL,
 max_files integer NOT NULL CHECK(max_files BETWEEN 1 AND 500), max_file_bytes bigint NOT NULL,
 max_total_bytes bigint NOT NULL, received_files integer NOT NULL DEFAULT 0, received_bytes bigint NOT NULL DEFAULT 0,
 expires_at timestamptz NOT NULL, revoked_at timestamptz, created_at timestamptz NOT NULL DEFAULT now()
);
ALTER TABLE images ADD COLUMN upload_request_id uuid REFERENCES upload_requests ON DELETE SET NULL;
CREATE INDEX images_request ON images(upload_request_id) WHERE upload_request_id IS NOT NULL;
CREATE TABLE guest_uploads (
 image_id text PRIMARY KEY REFERENCES images ON DELETE CASCADE,
 delete_hash text NOT NULL, created_at timestamptz NOT NULL DEFAULT now()
);
