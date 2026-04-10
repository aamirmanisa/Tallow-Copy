-- HackTheCart Postgres init: extensions and roles.
-- Run as superuser (or a role with CREATE EXTENSION privileges).

CREATE EXTENSION IF NOT EXISTS timescaledb CASCADE;
CREATE EXTENSION IF NOT EXISTS vector;       -- pgvector
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";

-- Application roles (idempotent).
-- Passwords are injected via psql -v vars or the install.sh env vars.
-- DO NOT hardcode production passwords here.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_app') THEN
        CREATE ROLE hackthecart_app LOGIN PASSWORD current_setting('app.db_app_password', true);
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_readonly') THEN
        CREATE ROLE hackthecart_readonly LOGIN PASSWORD current_setting('app.db_ro_password', true);
    END IF;
EXCEPTION WHEN OTHERS THEN
    -- Fallback for dev: if psql vars not set, create with dev defaults
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_app') THEN
        CREATE ROLE hackthecart_app LOGIN PASSWORD 'dev_only_change_me';
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_readonly') THEN
        CREATE ROLE hackthecart_readonly LOGIN PASSWORD 'dev_only_change_me';
    END IF;
END$$;

GRANT CONNECT ON DATABASE current_database() TO hackthecart_app, hackthecart_readonly;
