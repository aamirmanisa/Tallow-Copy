-- Row-level security: users can only access their own watchlists, lists, and pantry.
-- The application must SET app.user_id (as text-encoded BIGINT) per request via
--   SELECT set_config('app.user_id', $1, true);

ALTER TABLE watchlists ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS watchlists_user_isolation ON watchlists;
CREATE POLICY watchlists_user_isolation ON watchlists
    FOR ALL
    USING (
        user_id = NULLIF(current_setting('app.user_id', true), '')::BIGINT
        OR household_id IN (
            SELECT household_id FROM household_members
            WHERE user_id::text = current_setting('app.user_id', true)
        )
    );

ALTER TABLE shopping_lists ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS shopping_lists_user_isolation ON shopping_lists;
CREATE POLICY shopping_lists_user_isolation ON shopping_lists
    FOR ALL
    USING (
        user_id = NULLIF(current_setting('app.user_id', true), '')::BIGINT
        OR household_id IN (
            SELECT household_id FROM household_members
            WHERE user_id::text = current_setting('app.user_id', true)
        )
    );

ALTER TABLE user_pantry ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS pantry_isolation ON user_pantry;
CREATE POLICY pantry_isolation ON user_pantry
    FOR ALL
    USING (user_id = NULLIF(current_setting('app.user_id', true), '')::BIGINT);

-- Grant access to the application role; RLS still applies.
GRANT SELECT, INSERT, UPDATE, DELETE ON watchlists, shopping_lists, user_pantry TO hackthecart_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO hackthecart_app;
