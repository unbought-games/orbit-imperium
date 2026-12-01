-- The first edit freezes the reporter's validated filing. Each later revision
-- is attributable to its editor through the transactional edit_copy receipt.
ALTER TABLE press_filed_copy
    ADD COLUMN revision integer NOT NULL DEFAULT 1,
    ADD COLUMN original_copy jsonb,
    ADD CHECK ((revision = 1 AND original_copy IS NULL) OR
               (revision > 1 AND original_copy IS NOT NULL));
