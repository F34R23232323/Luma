CREATE TABLE users (
 id uuid PRIMARY KEY, name text NOT NULL, email text UNIQUE NOT NULL, password_hash text NOT NULL,
 role text NOT NULL DEFAULT 'user' CHECK(role IN ('admin','user')),
 quota bigint NOT NULL DEFAULT 10737418240 CHECK(quota > 0), settings jsonb NOT NULL DEFAULT '{}',
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE sessions (token_hash text PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, expires_at timestamptz NOT NULL, created_at timestamptz NOT NULL DEFAULT now());
CREATE TABLE folders (id uuid PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, parent_id uuid REFERENCES folders ON DELETE RESTRICT, name text NOT NULL CHECK(length(name) BETWEEN 1 AND 120), color text NOT NULL DEFAULT '#b7a1ff', created_at timestamptz NOT NULL DEFAULT now());
CREATE UNIQUE INDEX folder_siblings ON folders(owner_id, COALESCE(parent_id,'00000000-0000-0000-0000-000000000000'::uuid),name);
CREATE TABLE collections (id uuid PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, name text NOT NULL CHECK(length(name) BETWEEN 1 AND 120), description text NOT NULL DEFAULT '', created_at timestamptz NOT NULL DEFAULT now());
CREATE TABLE profiles (
 id uuid PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, name text NOT NULL,
 folder_id uuid REFERENCES folders ON DELETE RESTRICT, collection_id uuid REFERENCES collections ON DELETE SET NULL,
 token_hash text UNIQUE NOT NULL, visibility text NOT NULL DEFAULT 'unlisted' CHECK(visibility IN('private','unlisted','public')),
 tags text[] NOT NULL DEFAULT '{}', date_routing text NOT NULL DEFAULT 'none' CHECK(date_routing IN('none','year','month','day')),
 expires_hours integer CHECK(expires_hours BETWEEN 1 AND 8760), max_size bigint NOT NULL DEFAULT 20971520,
 revoked_at timestamptz, last_used_at timestamptz, upload_count bigint NOT NULL DEFAULT 0, created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE images (
 id text PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, folder_id uuid REFERENCES folders ON DELETE SET NULL,
 title text NOT NULL, filename text NOT NULL, description text NOT NULL DEFAULT '', extension text NOT NULL,
 mime text NOT NULL, size bigint NOT NULL CHECK(size >= 0), width integer NOT NULL, height integer NOT NULL,
 storage_key text NOT NULL, sha256 text NOT NULL, visibility text NOT NULL DEFAULT 'private' CHECK(visibility IN('private','unlisted','public')),
 tags text[] NOT NULL DEFAULT '{}', favorite boolean NOT NULL DEFAULT false, source text NOT NULL DEFAULT 'Web',
 frames integer NOT NULL DEFAULT 1, views bigint NOT NULL DEFAULT 0, downloads bigint NOT NULL DEFAULT 0,
 expires_at timestamptz, deleted_at timestamptz, created_at timestamptz NOT NULL DEFAULT now(), updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX images_owner_created ON images(owner_id, created_at DESC);
CREATE INDEX images_folder ON images(folder_id);
CREATE INDEX images_hash ON images(owner_id, sha256);
CREATE INDEX images_tags ON images USING gin(tags);
CREATE TABLE collection_images (collection_id uuid NOT NULL REFERENCES collections ON DELETE CASCADE, image_id text NOT NULL REFERENCES images ON DELETE CASCADE, PRIMARY KEY(collection_id,image_id));
CREATE TABLE shares (id uuid PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, image_id text NOT NULL REFERENCES images ON DELETE CASCADE, token_hash text NOT NULL UNIQUE, label text NOT NULL DEFAULT '', expires_at timestamptz, revoked_at timestamptz, created_at timestamptz NOT NULL DEFAULT now());
CREATE TABLE events (id bigserial PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, image_id text, kind text NOT NULL, detail text NOT NULL DEFAULT '', bytes bigint NOT NULL DEFAULT 0, created_at timestamptz NOT NULL DEFAULT now());
CREATE INDEX events_owner_date ON events(owner_id,created_at DESC);
CREATE TABLE jobs (id bigserial PRIMARY KEY, image_id text REFERENCES images ON DELETE CASCADE, kind text NOT NULL, status text NOT NULL DEFAULT 'pending', attempts integer NOT NULL DEFAULT 0, error text, available_at timestamptz NOT NULL DEFAULT now(), locked_at timestamptz, created_at timestamptz NOT NULL DEFAULT now());
CREATE INDEX jobs_pending ON jobs(status,available_at);
