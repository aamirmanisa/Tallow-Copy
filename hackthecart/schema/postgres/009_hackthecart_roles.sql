-- 009_hackthecart_roles.sql
-- Rename legacy glint_* roles to hackthecart_*. Idempotent on fresh installs.

BEGIN;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'glint_app') THEN
        IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_app') THEN
            EXECUTE 'ALTER ROLE glint_app RENAME TO hackthecart_app';
        ELSE
            RAISE NOTICE 'hackthecart_app already exists; skipping rename of glint_app';
        END IF;
    END IF;

    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'glint_readonly') THEN
        IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_readonly') THEN
            EXECUTE 'ALTER ROLE glint_readonly RENAME TO hackthecart_readonly';
        ELSE
            RAISE NOTICE 'hackthecart_readonly already exists; skipping rename of glint_readonly';
        END IF;
    END IF;
END $$;

-- Update role comments (safe even if role didn't need renaming).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_app') THEN
        EXECUTE 'COMMENT ON ROLE hackthecart_app IS ''HackTheCart application role: full DML on app schema''';
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_readonly') THEN
        EXECUTE 'COMMENT ON ROLE hackthecart_readonly IS ''HackTheCart readonly role: SELECT-only for analytics''';
    END IF;
END $$;

COMMIT;
