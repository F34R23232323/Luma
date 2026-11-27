CREATE TABLE albums (
 id uuid PRIMARY KEY,
 owner_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 folder_id uuid REFERENCES folders(id) ON DELETE CASCADE,
 collection_id uuid REFERENCES collections(id) ON DELETE CASCADE,
 title text NOT NULL,
 description text NOT NULL DEFAULT '',
 alias text NOT NULL UNIQUE,
 password_hash text,
 cover_image text REFERENCES images(id) ON DELETE SET NULL,
 expires_at timestamptz,
 revoked_at timestamptz,
 created_at timestamptz NOT NULL DEFAULT now(),
 CHECK((folder_id IS NOT NULL)::integer+(collection_id IS NOT NULL)::integer=1)
);
CREATE INDEX albums_owner ON albums(owner_id,created_at DESC);
CREATE TABLE album_unlocks (
 token_hash text PRIMARY KEY,
 album_id uuid NOT NULL REFERENCES albums(id) ON DELETE CASCADE,
 expires_at timestamptz NOT NULL DEFAULT now()+interval '24 hours'
);
CREATE INDEX album_unlock_expiry ON album_unlocks(expires_at);
