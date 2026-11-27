CREATE TABLE upload_sessions (
 id uuid PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 filename text NOT NULL, size bigint NOT NULL CHECK(size BETWEEN 1 AND 20971520),
 offset_bytes bigint NOT NULL DEFAULT 0 CHECK(offset_bytes >= 0), options jsonb NOT NULL,
 result jsonb, created_at timestamptz NOT NULL DEFAULT now(), expires_at timestamptz NOT NULL DEFAULT now()+interval '1 day'
);
CREATE INDEX upload_sessions_owner ON upload_sessions(owner_id,expires_at);
ALTER TABLE profiles ADD COLUMN options jsonb NOT NULL DEFAULT '{}';
