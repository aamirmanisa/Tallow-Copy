-- HackTheCart Postgres init: extensions and roles.
-- Run as superuser (or a role with CREATE EXTENSION privileges).

CREATE EXTENSION IF NOT EXISTS timescaledb CASCADE;
CREATE EXTENSION IF NOT EXISTS vector;       -- pgvector
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";

-- Application roles (idempotent).
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_app') THEN
        CREATE ROLE hackthecart_app LOGIN PASSWORD 'change_me_in_prod';
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_readonly') THEN
        CREATE ROLE hackthecart_readonly LOGIN PASSWORD 'change_me_in_prod';
    END IF;
END$$;

GRANT CONNECT ON DATABASE current_database() TO hackthecart_app, hackthecart_readonly;
