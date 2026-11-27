CREATE TABLE brand_settings (
 id boolean PRIMARY KEY DEFAULT true CHECK(id), value jsonb NOT NULL,
 updated_at timestamptz NOT NULL DEFAULT now()
);
-- Small public branding files are transactionally backed up with the database.
-- They are separate from private media and may contain only normalized rasters or WOFF2.
CREATE TABLE brand_assets (
 id uuid PRIMARY KEY, kind text NOT NULL CHECK(kind IN ('logo','favicon','font')),
 mime text NOT NULL, sha256 text NOT NULL, bytes bytea NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),
 CHECK(octet_length(bytes) BETWEEN 1 AND 2097152)
);
CREATE TRIGGER brand_settings_audit AFTER INSERT OR UPDATE OR DELETE ON brand_settings
 FOR EACH ROW EXECUTE FUNCTION audit_configuration_mutation();
CREATE TRIGGER brand_assets_audit AFTER INSERT OR DELETE ON brand_assets
 FOR EACH ROW EXECUTE FUNCTION audit_configuration_mutation();
