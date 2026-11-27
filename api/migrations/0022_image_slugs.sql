ALTER TABLE images ADD COLUMN custom_slug TEXT;
CREATE UNIQUE INDEX images_custom_slug_unique ON images(custom_slug) WHERE custom_slug IS NOT NULL;
ALTER TABLE images ADD CONSTRAINT images_custom_slug_valid CHECK (
    custom_slug IS NULL OR (
        custom_slug ~ '^[a-z0-9][a-z0-9_-]{0,79}$'
        AND custom_slug !~ '^[a-f0-9]{24}$'
    )
);
