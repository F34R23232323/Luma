CREATE TABLE files (
 id uuid PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 filename text NOT NULL, mime text NOT NULL, kind text NOT NULL CHECK(kind IN ('code','document','audio','video','archive')),
 size bigint NOT NULL CHECK(size BETWEEN 1 AND 20971520), storage_key text NOT NULL,
 sha256 text NOT NULL, share_hash text, share_expires_at timestamptz,
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX files_owner_created ON files(owner_id,created_at DESC,id);
CREATE TRIGGER file_deleted_storage AFTER DELETE ON files FOR EACH ROW EXECUTE FUNCTION queue_unreferenced_object();
