-- These database-side records commit with the mutation, even if a process exits
-- before its richer, actor-attributed application event is written. No credential
-- values, invitation tokens, domain challenges or policy contents are copied.
CREATE FUNCTION audit_configuration_mutation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE target text;
BEGIN
 target := COALESCE(to_jsonb(NEW)->>'id',to_jsonb(OLD)->>'id',to_jsonb(NEW)->>'name',to_jsonb(OLD)->>'name','instance');
 INSERT INTO audit_events(kind,detail) VALUES('database',TG_OP||' '||TG_TABLE_NAME||' '||target);
 RETURN COALESCE(NEW,OLD);
END $$;
CREATE TRIGGER users_admin_audit AFTER INSERT OR DELETE OR UPDATE OF role,quota,disabled,approved,bandwidth_limit,daily_upload_limit ON users FOR EACH ROW EXECUTE FUNCTION audit_configuration_mutation();
CREATE TRIGGER roles_admin_audit AFTER INSERT OR UPDATE OR DELETE ON roles FOR EACH ROW EXECUTE FUNCTION audit_configuration_mutation();
CREATE TRIGGER policy_admin_audit AFTER UPDATE ON instance_settings FOR EACH ROW EXECUTE FUNCTION audit_configuration_mutation();
CREATE TRIGGER domains_admin_audit AFTER INSERT OR UPDATE OR DELETE ON delivery_domains FOR EACH ROW EXECUTE FUNCTION audit_configuration_mutation();
CREATE TRIGGER invitations_admin_audit AFTER INSERT OR UPDATE OR DELETE ON invitations FOR EACH ROW EXECUTE FUNCTION audit_configuration_mutation();
CREATE TRIGGER tokens_admin_audit AFTER INSERT OR DELETE OR UPDATE OF revoked_at,scopes,expires_at,rate_limit ON api_tokens FOR EACH ROW EXECUTE FUNCTION audit_configuration_mutation();
