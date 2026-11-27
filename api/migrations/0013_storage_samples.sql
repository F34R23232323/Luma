CREATE TABLE storage_samples (
 owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 day date NOT NULL,
 bytes bigint NOT NULL,
 images bigint NOT NULL,
 sampled_at timestamptz NOT NULL DEFAULT now(),
 PRIMARY KEY(owner_id,day)
);
