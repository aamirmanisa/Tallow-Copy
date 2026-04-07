-- 19_product_snap.sql
-- Add SNAP/WIC eligibility columns for facet indexing.
ALTER TABLE canonical_products ADD COLUMN IF NOT EXISTS snap_eligible BOOLEAN DEFAULT FALSE;
ALTER TABLE canonical_products ADD COLUMN IF NOT EXISTS wic_eligible  BOOLEAN DEFAULT FALSE;
