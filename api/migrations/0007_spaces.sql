ALTER TABLE folders ADD COLUMN description text NOT NULL DEFAULT '';
ALTER TABLE folders ADD COLUMN icon text NOT NULL DEFAULT 'folder';
ALTER TABLE folders ADD COLUMN cover_image text REFERENCES images(id) ON DELETE SET NULL;
ALTER TABLE folders ADD COLUMN pinned boolean NOT NULL DEFAULT false;
ALTER TABLE folders ADD COLUMN favorite boolean NOT NULL DEFAULT false;
ALTER TABLE folders ADD COLUMN defaults jsonb NOT NULL DEFAULT '{}';
ALTER TABLE folders ADD COLUMN retention_days integer CHECK(retention_days BETWEEN 1 AND 3650);
ALTER TABLE collections ADD COLUMN rules jsonb;
ALTER TABLE collections ADD COLUMN cover_image text REFERENCES images(id) ON DELETE SET NULL;
ALTER TABLE collections ADD COLUMN pinned boolean NOT NULL DEFAULT false;
CREATE TABLE folder_permissions (
 folder_id uuid NOT NULL REFERENCES folders ON DELETE CASCADE,
 user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 created_at timestamptz NOT NULL DEFAULT now(),
 PRIMARY KEY(folder_id,user_id)
);
CREATE INDEX folder_permissions_user ON folder_permissions(user_id);
