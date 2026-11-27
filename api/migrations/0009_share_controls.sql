ALTER TABLE shares ADD COLUMN password_hash text;
ALTER TABLE shares ADD COLUMN allowed_users uuid[] NOT NULL DEFAULT '{}';
ALTER TABLE shares ADD COLUMN max_views bigint CHECK(max_views>0);
ALTER TABLE shares ADD COLUMN max_downloads bigint CHECK(max_downloads>0);
ALTER TABLE shares ADD COLUMN views bigint NOT NULL DEFAULT 0;
ALTER TABLE shares ADD COLUMN downloads bigint NOT NULL DEFAULT 0;
ALTER TABLE shares ADD COLUMN show_metadata boolean NOT NULL DEFAULT false;
ALTER TABLE shares ADD COLUMN show_description boolean NOT NULL DEFAULT false;
ALTER TABLE shares ADD COLUMN allow_original boolean NOT NULL DEFAULT true;
ALTER TABLE shares ADD COLUMN allow_transform boolean NOT NULL DEFAULT true;
ALTER TABLE shares ADD COLUMN alias text UNIQUE;
ALTER TABLE shares ADD COLUMN token_cipher text;
CREATE TABLE share_unlocks (
 token_hash text PRIMARY KEY,
 share_id uuid NOT NULL REFERENCES shares(id) ON DELETE CASCADE,
 expires_at timestamptz NOT NULL DEFAULT now()+interval '24 hours'
);
CREATE INDEX share_unlock_expiry ON share_unlocks(expires_at);
