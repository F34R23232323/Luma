CREATE TABLE instance_settings (id boolean PRIMARY KEY DEFAULT true CHECK(id), value jsonb NOT NULL DEFAULT '{}', updated_at timestamptz NOT NULL DEFAULT now());
INSERT INTO instance_settings(id) VALUES(true);
ALTER TABLE users DROP CONSTRAINT users_role_check;
CREATE TABLE roles (name text PRIMARY KEY, permissions text[] NOT NULL, builtin boolean NOT NULL DEFAULT false);
INSERT INTO roles(name,permissions,builtin) VALUES
 ('admin',ARRAY['*'],true),
 ('moderator',ARRAY['library','upload','share','moderate'],true),
 ('user',ARRAY['library','upload','share'],true);
ALTER TABLE users ADD CONSTRAINT users_role_fkey FOREIGN KEY(role) REFERENCES roles(name);
ALTER TABLE users ADD COLUMN username text;
CREATE UNIQUE INDEX users_username ON users(lower(username)) WHERE username IS NOT NULL;
ALTER TABLE users ADD COLUMN email_verified boolean NOT NULL DEFAULT true;
ALTER TABLE users ADD COLUMN approved boolean NOT NULL DEFAULT true;
ALTER TABLE users ADD COLUMN bio text NOT NULL DEFAULT '';
ALTER TABLE users ADD COLUMN avatar_image text REFERENCES images ON DELETE SET NULL;
ALTER TABLE users ADD COLUMN totp_secret text;
ALTER TABLE users ADD COLUMN totp_last_step bigint NOT NULL DEFAULT -1;
ALTER TABLE sessions ADD COLUMN label text NOT NULL DEFAULT 'Browser';
ALTER TABLE sessions ADD COLUMN last_used_at timestamptz NOT NULL DEFAULT now();
ALTER TABLE sessions ADD COLUMN trusted boolean NOT NULL DEFAULT false;
CREATE TABLE recovery_codes (user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, code_hash text NOT NULL, PRIMARY KEY(user_id,code_hash));
CREATE TABLE account_actions (token_hash text PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, kind text NOT NULL CHECK(kind IN('verify','reset')), expires_at timestamptz NOT NULL, created_at timestamptz NOT NULL DEFAULT now());
CREATE TABLE invitations (id uuid PRIMARY KEY, email text NOT NULL, role text NOT NULL REFERENCES roles(name), token_hash text UNIQUE NOT NULL, created_by uuid REFERENCES users ON DELETE SET NULL, expires_at timestamptz NOT NULL, used_at timestamptz, created_at timestamptz NOT NULL DEFAULT now());
CREATE TABLE passkeys (id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, name text NOT NULL, credential jsonb NOT NULL, created_at timestamptz NOT NULL DEFAULT now(), last_used_at timestamptz);
CREATE TABLE api_tokens (id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, name text NOT NULL, token_hash text UNIQUE NOT NULL, scopes text[] NOT NULL, rate_limit integer NOT NULL CHECK(rate_limit BETWEEN 1 AND 1000), expires_at timestamptz, revoked_at timestamptz, last_used_at timestamptz, created_at timestamptz NOT NULL DEFAULT now());
CREATE TABLE login_history (id bigserial PRIMARY KEY, user_id uuid REFERENCES users ON DELETE CASCADE, method text NOT NULL, success boolean NOT NULL, agent text NOT NULL, created_at timestamptz NOT NULL DEFAULT now());
CREATE INDEX login_history_user ON login_history(user_id,created_at DESC);
CREATE TABLE mail_jobs (id uuid PRIMARY KEY, encrypted_message text NOT NULL, status text NOT NULL DEFAULT 'pending', attempts integer NOT NULL DEFAULT 0, available_at timestamptz NOT NULL DEFAULT now(), created_at timestamptz NOT NULL DEFAULT now());
CREATE TABLE oidc_identities (issuer text NOT NULL, subject text NOT NULL, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, PRIMARY KEY(issuer,subject));
-- Keep queued object deletions after an account is removed. These keys were generated
-- by trusted image records; they never authorize access or arbitrary object deletion.
ALTER TABLE garbage_objects DROP CONSTRAINT garbage_objects_owner_id_fkey;
