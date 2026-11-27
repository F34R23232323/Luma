ALTER TABLE images ADD COLUMN moderation_blocked boolean NOT NULL DEFAULT false;
ALTER TABLE users ADD COLUMN bandwidth_limit bigint NOT NULL DEFAULT 0 CHECK(bandwidth_limit>=0);
ALTER TABLE users ADD COLUMN daily_upload_limit integer NOT NULL DEFAULT 0 CHECK(daily_upload_limit>=0);
CREATE TABLE account_usage (owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, day date NOT NULL DEFAULT current_date, uploads bigint NOT NULL DEFAULT 0, bandwidth bigint NOT NULL DEFAULT 0, PRIMARY KEY(owner_id,day));
CREATE TABLE content_reports (id uuid PRIMARY KEY, image_id text REFERENCES images ON DELETE SET NULL, reporter_id uuid REFERENCES users ON DELETE SET NULL, reason text NOT NULL, status text NOT NULL DEFAULT 'open' CHECK(status IN('open','dismissed','removed')), resolution text NOT NULL DEFAULT '', resolved_by uuid REFERENCES users ON DELETE SET NULL, created_at timestamptz NOT NULL DEFAULT now(), resolved_at timestamptz);
CREATE INDEX content_reports_status ON content_reports(status,created_at DESC);
CREATE UNIQUE INDEX content_reports_once ON content_reports(image_id,reporter_id) WHERE status='open';
CREATE TABLE audit_events (id bigserial PRIMARY KEY, actor_id uuid, kind text NOT NULL, detail text NOT NULL, image_id text, created_at timestamptz NOT NULL DEFAULT now());
CREATE INDEX audit_events_date ON audit_events(created_at DESC);
CREATE FUNCTION retain_audit_event() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF NEW.kind IN('admin','security','moderation') THEN INSERT INTO audit_events(actor_id,kind,detail,image_id,created_at) VALUES(NEW.owner_id,NEW.kind,NEW.detail,NEW.image_id,NEW.created_at); END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER events_audit AFTER INSERT ON events FOR EACH ROW EXECUTE FUNCTION retain_audit_event();
INSERT INTO audit_events(actor_id,kind,detail,image_id,created_at) SELECT owner_id,kind,detail,image_id,created_at FROM events WHERE kind IN('admin','security','moderation');
CREATE TABLE worker_heartbeats (id uuid PRIMARY KEY, seen_at timestamptz NOT NULL DEFAULT now(), job_id bigint);
CREATE TABLE operation_logs (id bigserial PRIMARY KEY, component text NOT NULL, level text NOT NULL, message text NOT NULL, job_id bigint, created_at timestamptz NOT NULL DEFAULT now());
CREATE INDEX operation_logs_date ON operation_logs(created_at DESC);
