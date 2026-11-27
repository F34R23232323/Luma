-- Initialization is permanent even if an operator later removes all accounts.
CREATE TABLE setup_state (
 id boolean PRIMARY KEY DEFAULT true CHECK(id),
 completed boolean NOT NULL DEFAULT false,
 completed_at timestamptz
);
INSERT INTO setup_state(id,completed,completed_at)
 SELECT true, EXISTS(SELECT 1 FROM users), CASE WHEN EXISTS(SELECT 1 FROM users) THEN now() END;
CREATE TRIGGER setup_state_audit AFTER UPDATE ON setup_state
 FOR EACH ROW EXECUTE FUNCTION audit_configuration_mutation();
