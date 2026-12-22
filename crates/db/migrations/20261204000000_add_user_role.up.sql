CREATE TYPE user_role AS ENUM ('read', 'write');
ALTER TABLE users ADD COLUMN role user_role NOT NULL DEFAULT 'read';
