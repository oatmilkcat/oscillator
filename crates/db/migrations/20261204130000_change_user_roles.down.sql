ALTER TABLE users ALTER COLUMN role TYPE text USING role::text;
DROP TYPE user_role;
CREATE TYPE user_role AS ENUM ('read', 'write');
ALTER TABLE users ALTER COLUMN role TYPE user_role USING CASE role WHEN 'user' THEN 'read' ELSE 'write' END;
