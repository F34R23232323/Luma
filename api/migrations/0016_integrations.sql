ALTER TABLE images ADD COLUMN upload_profile_id uuid REFERENCES profiles ON DELETE SET NULL;
ALTER TABLE shares ADD COLUMN expiration_notified_at timestamptz;
CREATE TABLE webhooks (
 id uuid PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 name text NOT NULL, hostname text NOT NULL, url_cipher text NOT NULL, secret_cipher text NOT NULL,
 kind text NOT NULL CHECK(kind IN('generic','discord')), events text[] NOT NULL,
 profile_id uuid REFERENCES profiles ON DELETE CASCADE, enabled boolean NOT NULL DEFAULT true,
 dropped bigint NOT NULL DEFAULT 0, created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE webhook_deliveries (
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(), webhook_id uuid NOT NULL REFERENCES webhooks ON DELETE CASCADE,
 payload jsonb NOT NULL, status text NOT NULL DEFAULT 'pending' CHECK(status IN('pending','running','done','failed','cancelled')),
 attempts integer NOT NULL DEFAULT 0, available_at timestamptz NOT NULL DEFAULT now(), locked_at timestamptz,
 response_code integer, error text, created_at timestamptz NOT NULL DEFAULT now(), finished_at timestamptz
);
CREATE INDEX webhook_pending ON webhook_deliveries(status,available_at);
CREATE INDEX webhook_history ON webhook_deliveries(webhook_id,created_at DESC);
CREATE TABLE notifications (
 id bigserial PRIMARY KEY, owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 kind text NOT NULL, title text NOT NULL, body text NOT NULL DEFAULT '', image_id text,
 read_at timestamptz, created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX notifications_owner ON notifications(owner_id,created_at DESC);
CREATE TABLE quota_notifications(owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,day date NOT NULL DEFAULT current_date,PRIMARY KEY(owner_id,day));

CREATE FUNCTION integration_event() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE event_type text; image_profile uuid; hook record; preference jsonb; notify boolean;
BEGIN
 event_type := CASE NEW.kind WHEN 'upload' THEN 'upload' WHEN 'trash' THEN 'delete' WHEN 'quota' THEN 'quota.warning' WHEN 'share.expired' THEN 'share.expired' WHEN 'moderation' THEN 'moderation' WHEN 'share' THEN CASE WHEN NEW.detail='Created a share link' THEN 'share.created' ELSE NULL END ELSE NULL END;
 IF event_type IS NOT NULL THEN
  SELECT upload_profile_id INTO image_profile FROM images WHERE id=NEW.image_id;
  FOR hook IN SELECT id FROM webhooks WHERE owner_id=NEW.owner_id AND enabled AND event_type=ANY(events) AND (profile_id IS NULL OR profile_id=image_profile) LOOP
   -- Bound each endpoint's pending queue; expose overflow explicitly to its owner.
   PERFORM pg_advisory_xact_lock(hashtextextended(hook.id::text,71839));
   IF (SELECT count(*) FROM webhook_deliveries WHERE webhook_id=hook.id AND status IN('pending','running'))<1000 THEN
    INSERT INTO webhook_deliveries(webhook_id,payload) VALUES(hook.id,jsonb_build_object('event_id',NEW.id,'event',event_type,'created_at',NEW.created_at,'image_id',NEW.image_id,'detail',left(NEW.detail,300),'bytes',NEW.bytes));
   ELSE UPDATE webhooks SET dropped=dropped+1 WHERE id=hook.id;
   END IF;
  END LOOP;
 END IF;
 IF NEW.kind IN('upload','share','security','quota','moderation','integration','share.expired') THEN
  SELECT settings->'notifications'->NEW.kind INTO preference FROM users WHERE id=NEW.owner_id;
  notify := CASE WHEN jsonb_typeof(preference)='boolean' THEN preference::boolean ELSE NEW.kind IN('security','quota','moderation','integration') END;
  IF notify THEN INSERT INTO notifications(owner_id,kind,title,body,image_id) VALUES(NEW.owner_id,NEW.kind,CASE NEW.kind WHEN 'upload' THEN 'Image uploaded' WHEN 'share' THEN 'Sharing activity' WHEN 'security' THEN 'Account security' WHEN 'quota' THEN 'Storage is almost full' WHEN 'moderation' THEN 'Image moderation' WHEN 'integration' THEN 'Integration needs attention' ELSE 'Share link expired' END,left(NEW.detail,1000),NEW.image_id); END IF;
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER events_integrations AFTER INSERT ON events FOR EACH ROW EXECUTE FUNCTION integration_event();
CREATE FUNCTION moderation_integration_event() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF NEW.moderation_blocked IS DISTINCT FROM OLD.moderation_blocked THEN INSERT INTO events(owner_id,image_id,kind,detail) VALUES(NEW.owner_id,NEW.id,'moderation',CASE WHEN NEW.moderation_blocked THEN 'A moderator blocked this image.' ELSE 'A moderator released this image.' END); END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER images_moderation_event AFTER UPDATE OF moderation_blocked ON images FOR EACH ROW EXECUTE FUNCTION moderation_integration_event();
CREATE FUNCTION report_notification() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 INSERT INTO notifications(owner_id,kind,title,body,image_id) SELECT u.id,'report','New image report','A signed-in viewer submitted an image for review.',NEW.image_id FROM users u JOIN roles r ON r.name=u.role WHERE NOT u.disabled AND (u.settings->'notifications'->'report') IS DISTINCT FROM 'false'::jsonb AND ('*'=ANY(r.permissions) OR 'moderate'=ANY(r.permissions));
 RETURN NEW;
END $$;
CREATE TRIGGER report_notifications AFTER INSERT ON content_reports FOR EACH ROW EXECUTE FUNCTION report_notification();
