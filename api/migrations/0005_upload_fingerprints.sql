ALTER TABLE upload_sessions ADD COLUMN fingerprint text CHECK(fingerprint IS NULL OR fingerprint ~ '^[a-f0-9]{64}$');
ALTER TABLE profiles DROP CONSTRAINT profiles_date_routing_check;
ALTER TABLE profiles ADD CONSTRAINT profiles_date_routing_check CHECK(date_routing IN('none','year','month','monthname','day'));
