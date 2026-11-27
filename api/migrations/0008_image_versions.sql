CREATE TABLE image_versions (
 id uuid PRIMARY KEY,
 image_id text NOT NULL REFERENCES images(id) ON DELETE CASCADE,
 owner_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 label text NOT NULL DEFAULT '',
 filename text NOT NULL,
 storage_key text NOT NULL,
 sha256 text NOT NULL,
 extension text NOT NULL,
 mime text NOT NULL,
 size bigint NOT NULL CHECK(size>=0),
 width integer NOT NULL,
 height integer NOT NULL,
 frames integer NOT NULL DEFAULT 1,
 metadata jsonb NOT NULL DEFAULT '{}',
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX image_versions_parent ON image_versions(image_id,created_at DESC);
CREATE INDEX image_versions_owner ON image_versions(owner_id);
CREATE TRIGGER version_deleted_storage AFTER DELETE ON image_versions FOR EACH ROW EXECUTE FUNCTION queue_unreferenced_object();
