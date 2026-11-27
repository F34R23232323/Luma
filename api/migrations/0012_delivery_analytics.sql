-- No raw IP addresses, complete user agents, referrer paths or credentials.
CREATE TABLE delivery_events (
 id bigserial PRIMARY KEY,
 owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 image_id text,
 folder_id uuid,
 kind text NOT NULL CHECK(kind IN ('direct','thumbnail','download','viewer')),
 status smallint NOT NULL,
 bytes bigint NOT NULL CHECK(bytes>=0),
 visitor text,
 bot boolean NOT NULL,
 referrer text NOT NULL DEFAULT '',
 browser text NOT NULL,
 os text NOT NULL,
 device text NOT NULL,
 country text,
 cache text NOT NULL CHECK(cache IN ('original','hit','miss','browser','none')),
 format text NOT NULL DEFAULT '',
 elapsed_ms integer NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX delivery_events_owner_date ON delivery_events(owner_id,created_at DESC);
CREATE INDEX delivery_events_image_date ON delivery_events(image_id,created_at DESC);
CREATE INDEX delivery_events_folder_date ON delivery_events(folder_id,created_at DESC);
CREATE INDEX delivery_events_date ON delivery_events(created_at);
