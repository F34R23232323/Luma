-- Synchronize event admission with disable/delete and manual retries.
CREATE OR REPLACE FUNCTION integration_event() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE event_type text; image_profile uuid; hook record; preference jsonb; notify boolean;
BEGIN
 event_type := CASE NEW.kind WHEN 'upload' THEN 'upload' WHEN 'trash' THEN 'delete' WHEN 'quota' THEN 'quota.warning' WHEN 'share.expired' THEN 'share.expired' WHEN 'moderation' THEN 'moderation' WHEN 'share' THEN CASE WHEN NEW.detail='Created a share link' THEN 'share.created' ELSE NULL END ELSE NULL END;
 IF event_type IS NOT NULL THEN
  SELECT upload_profile_id INTO image_profile FROM images WHERE id=NEW.image_id;
  FOR hook IN SELECT id FROM webhooks WHERE owner_id=NEW.owner_id AND enabled AND event_type=ANY(events) AND (profile_id IS NULL OR profile_id=image_profile) ORDER BY id LOOP
   -- Bound each endpoint's pending queue; expose overflow explicitly to its owner.
   PERFORM pg_advisory_xact_lock(hashtextextended(hook.id::text,71839));
   IF NOT EXISTS(SELECT 1 FROM webhooks WHERE id=hook.id AND enabled) THEN CONTINUE; END IF;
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
