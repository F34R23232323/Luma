CREATE TABLE delivery_domains (
 id uuid PRIMARY KEY,
 hostname text NOT NULL UNIQUE,
 kind text NOT NULL CHECK (kind IN ('image','short')),
 path_prefix text NOT NULL CHECK (path_prefix IN ('/i/','/img/','/media/','/r/')),
 challenge text NOT NULL,
 verified_at timestamptz,
 checked_at timestamptz,
 healthy boolean NOT NULL DEFAULT false,
 health_error text,
 created_by uuid REFERENCES users(id) ON DELETE SET NULL,
 created_at timestamptz NOT NULL DEFAULT now()
);
