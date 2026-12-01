-- Preserve the provenance of the deadline after real time catches up with it.
ALTER TABLE press_production ADD COLUMN rehearsal boolean NOT NULL DEFAULT false;
UPDATE press_production p SET rehearsal = true WHERE EXISTS (
    SELECT 1 FROM press_turns t WHERE t.production=p.id
        AND t.history #>> '{0,controlled_clock}' = 'true'
);
