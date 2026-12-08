-- A constant default makes historical and in-flight operations readable without
-- rewriting the table. Each entry is decoded to a typed unpaid building plan.
ALTER TABLE constructions ADD COLUMN waiting jsonb NOT NULL DEFAULT '[]'::jsonb;
