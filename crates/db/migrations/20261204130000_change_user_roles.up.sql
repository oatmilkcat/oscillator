ALTER TABLE users ALTER COLUMN role DROP DEFAULT;
ALTER TABLE users ALTER COLUMN role TYPE text USING role::text;
DROP TYPE user_role;
CREATE TYPE user_role AS ENUM ('user', 'editor', 'admin');
ALTER TABLE users ALTER COLUMN role TYPE user_role USING CASE role WHEN 'write' THEN 'admin'::user_role ELSE 'user'::user_role END;
ALTER TABLE users ALTER COLUMN role SET DEFAULT 'user';
