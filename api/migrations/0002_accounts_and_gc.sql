ALTER TABLE users ADD COLUMN disabled boolean NOT NULL DEFAULT false;
CREATE TABLE garbage_objects (
 storage_key text PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 eligible_at timestamptz NOT NULL DEFAULT now()+interval '24 hours'
);
CREATE OR REPLACE FUNCTION queue_unreferenced_object() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 INSERT INTO garbage_objects(storage_key,owner_id) VALUES(OLD.storage_key,OLD.owner_id)
 ON CONFLICT(storage_key) DO UPDATE SET eligible_at=now()+interval '24 hours';
 RETURN OLD;
END;
$$;
CREATE TRIGGER image_deleted_storage AFTER DELETE ON images FOR EACH ROW EXECUTE FUNCTION queue_unreferenced_object();
