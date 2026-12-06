-- An open production owns the editor's running lineup. Missed closes remain
-- visible to operators without forging a public archive issue.
ALTER TABLE press_production
    ADD COLUMN missed boolean NOT NULL DEFAULT false,
    ADD COLUMN close_detail jsonb,
    ADD COLUMN masthead text,
    ADD COLUMN figures jsonb,
    ADD COLUMN art_selection uuid[],
    ADD CHECK (NOT (missed AND published));

-- A short first proof from an older worker may already have saved a lineup
-- before commissioning replacements. Preserve that editorial choice.
UPDATE press_production p SET selection=ARRAY(
    SELECT article::uuid FROM jsonb_array_elements_text(r.result->'retained') article
) FROM press_turns t JOIN press_tool_receipts r ON r.turn_id=t.id
WHERE t.production=p.id AND t.cause='edit' AND r.tool='select_for_edition'
  AND r.result ? 'retained' AND p.selection IS NULL AND NOT p.published;

-- Keep the old writer's ON CONFLICT(turn_id) arbiter throughout a rolling
-- upgrade. New sessions write multiple independent filings using session_id.
ALTER TABLE press_filed_copy ALTER COLUMN turn_id DROP NOT NULL,
    ADD COLUMN session_id uuid REFERENCES press_turns ON DELETE CASCADE,
    ADD COLUMN author_turn_id uuid GENERATED ALWAYS AS (coalesce(session_id,turn_id)) STORED,
    ADD CHECK (num_nonnulls(session_id,turn_id)=1),
    ADD COLUMN filed_at bigint;
UPDATE press_filed_copy c SET filed_at=t.available_at FROM press_turns t WHERE t.id=c.turn_id;
ALTER TABLE press_filed_copy ALTER COLUMN filed_at SET NOT NULL,
    ALTER COLUMN filed_at SET DEFAULT (extract(epoch FROM clock_timestamp())*1000)::bigint;
CREATE INDEX press_filed_copy_by_turn ON press_filed_copy(author_turn_id,filed_at DESC);
ALTER TABLE press_turns ADD COLUMN last_served_at bigint;
CREATE INDEX press_turns_by_staff ON press_turns(staff,lease_until) WHERE lease_token IS NOT NULL;

ALTER TABLE press_staff DROP CONSTRAINT press_staff_desk_check;
ALTER TABLE press_editorial_guidance DROP CONSTRAINT press_editorial_guidance_desk_check;
ALTER TABLE press_illustrations DROP CONSTRAINT press_illustrations_pkey,
    DROP CONSTRAINT press_illustrations_clipping_key, ADD PRIMARY KEY (clipping),
    ALTER COLUMN edition DROP NOT NULL, ADD UNIQUE(edition),
    ADD COLUMN inside_edition uuid REFERENCES press_editions ON DELETE CASCADE,
    ADD COLUMN publication uuid GENERATED ALWAYS AS (coalesce(edition,inside_edition)) STORED,
    ADD CHECK (num_nonnulls(edition,inside_edition)=1);
CREATE INDEX press_illustrations_by_publication ON press_illustrations(publication);
CREATE INDEX press_illustrations_ready ON press_illustrations(available_at,clipping) WHERE asset_key IS NULL;
CREATE INDEX press_observations_received ON press_observations(universe,epoch,recorded_at DESC,position DESC);
