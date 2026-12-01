-- Only deliberately public biographies belong here. Staff personas and dismissal
-- deliberations remain private inputs to the newsroom.
ALTER TABLE press_staff ADD COLUMN public_bio text;
CREATE TABLE press_house_bylines (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    byline text NOT NULL,
    desk text NOT NULL CHECK (desk IN ('census','editorial','archive')),
    first_at bigint NOT NULL,
    UNIQUE(universe,epoch,byline)
);
ALTER TABLE press_records
    ADD COLUMN credited_staff uuid REFERENCES press_staff,
    ADD COLUMN credited_house uuid REFERENCES press_house_bylines,
    ADD CHECK (num_nonnulls(credited_staff,credited_house) <= 1 AND
               (kind='Clipping' OR num_nonnulls(credited_staff,credited_house)=0));

CREATE INDEX press_author_bibliography ON press_records
    (universe, (COALESCE(credited_staff,credited_house)), at_ms DESC, id DESC)
    WHERE kind='Clipping';

CREATE TABLE press_published_personnel (
    former uuid PRIMARY KEY REFERENCES press_staff,
    successor uuid NOT NULL UNIQUE REFERENCES press_staff,
    clipping uuid NOT NULL REFERENCES press_records ON DELETE CASCADE,
    public_reason text
);
CREATE FUNCTION press_backfill_author_credits(target_universe uuid,target_epoch uuid,target_noon bigint)
RETURNS void LANGUAGE sql AS $credits$
-- The same reporter name can appear on two desks or on both sides of a firing.
-- Replay the actual order of selected copy, including emergency print's default
-- ordering. Confirm the filed text before connecting the historical identities.
WITH filed AS (
    SELECT p.universe,p.epoch,p.deadline,c.copy,t.staff,
           row_number() OVER (PARTITION BY p.id ORDER BY array_position(p.selection,c.id),t.available_at,t.cause) AS position
    FROM press_production p
    JOIN press_turns t ON t.production=p.id
    JOIN press_filed_copy c ON c.turn_id=t.id
    WHERE (target_universe IS NULL OR (p.universe,p.epoch,p.deadline)=(target_universe,target_epoch,target_noon)) AND p.published AND (p.selection IS NULL OR c.id=ANY(p.selection))
), printed AS (
    SELECT e.universe,e.epoch,e.closes_at,a.article,a.position
    FROM press_editions e
    CROSS JOIN LATERAL jsonb_array_elements(e.edition->'articles') WITH ORDINALITY AS a(article,position)
    WHERE target_universe IS NULL OR (e.universe,e.epoch,e.closes_at)=(target_universe,target_epoch,target_noon)
)
UPDATE press_records r SET credited_staff=f.staff
FROM printed a JOIN filed f ON f.universe=a.universe AND f.epoch=a.epoch
  AND f.deadline=a.closes_at AND f.position=a.position
  AND (f.copy->>'byline',f.copy->>'headline',f.copy->>'body')=
      (a.article->>'byline',a.article->>'headline',a.article->>'body')
WHERE r.universe=a.universe AND r.epoch=a.epoch AND r.kind='Clipping' AND r.id=(a.article->>'id')::uuid;

-- Editions printed without worker filing history may still have an unambiguous
-- named reporter. Ambiguous legacy bylines get their own archive profile.
WITH unambiguous AS (
    SELECT r.id,(array_agg(s.id))[1] AS staff
    FROM press_records r JOIN press_staff s ON s.universe=r.universe AND s.epoch=r.epoch
      AND s.byline=r.data #>> '{article,byline}' AND s.hired_at<=r.at_ms
    WHERE r.kind='Clipping' AND r.credited_staff IS NULL AND r.credited_house IS NULL
      AND (target_universe IS NULL OR (r.universe,r.epoch,r.at_ms)=(target_universe,target_epoch,target_noon))
      AND s.byline NOT IN ('The Census Desk','Office of the Editor')
    GROUP BY r.id HAVING count(*)=1
)
UPDATE press_records r SET credited_staff=u.staff FROM unambiguous u WHERE u.id=r.id;

INSERT INTO press_house_bylines(universe,epoch,byline,desk,first_at)
SELECT universe,epoch,data #>> '{article,byline}',
    CASE data #>> '{article,byline}' WHEN 'The Census Desk' THEN 'census'
        WHEN 'Office of the Editor' THEN 'editorial' ELSE 'archive' END,min(at_ms)
FROM press_records WHERE kind='Clipping' AND credited_staff IS NULL AND credited_house IS NULL
  AND (target_universe IS NULL OR (universe,epoch,at_ms)=(target_universe,target_epoch,target_noon))
GROUP BY universe,epoch,data #>> '{article,byline}'
ON CONFLICT(universe,epoch,byline) DO NOTHING;
UPDATE press_records r SET credited_house=b.id FROM press_house_bylines b
WHERE r.kind='Clipping' AND r.credited_staff IS NULL AND r.credited_house IS NULL AND (r.universe,r.epoch)=(b.universe,b.epoch)
  AND (target_universe IS NULL OR (r.universe,r.epoch,r.at_ms)=(target_universe,target_epoch,target_noon))
  AND r.data #>> '{article,byline}'=b.byline;

-- Legacy personnel notices announced the replacement. They never printed the
-- private dismissal reason. Retain the link to the actual printed announcement.
INSERT INTO press_published_personnel(former,successor,clipping)
SELECT old.id,new.id,r.id FROM press_tool_receipts tool
JOIN press_turns t ON t.id=tool.turn_id
JOIN press_production p ON p.id=t.production AND p.published
JOIN press_staff old ON old.universe=p.universe AND old.epoch=p.epoch AND old.id::text=tool.result->>'dismissed'
JOIN press_staff new ON new.universe=p.universe AND new.epoch=p.epoch AND new.id::text=tool.result->>'successor'
JOIN press_records r ON r.universe=p.universe AND r.epoch=p.epoch AND r.at_ms=p.deadline AND r.kind='Clipping'
JOIN press_house_bylines b ON b.id=r.credited_house AND b.desk='editorial'
WHERE (target_universe IS NULL OR (p.universe,p.epoch,p.deadline)=(target_universe,target_epoch,target_noon))
  AND tool.tool='dismiss_staff' AND r.data #>> '{article,section}'='Personnel'
  AND strpos(r.data #>> '{article,body}', 'dismissed ' || old.byline || ' from the ' || old.desk ||
             ' desk. ' || new.byline || ' takes over the beat.')>0
ON CONFLICT DO NOTHING;

$credits$;
SELECT press_backfill_author_credits(NULL,NULL,NULL);
-- During a rolling upgrade, an old publisher still commits the filed copy and
-- marks its production published in one transaction. Fence that same boundary.
CREATE FUNCTION press_legacy_author_credits() RETURNS trigger LANGUAGE plpgsql AS $trigger$
BEGIN
    IF EXISTS(SELECT 1 FROM press_records WHERE universe=NEW.universe AND epoch=NEW.epoch
        AND at_ms=NEW.deadline AND kind='Clipping' AND credited_staff IS NULL AND credited_house IS NULL) THEN
        PERFORM press_backfill_author_credits(NEW.universe,NEW.epoch,NEW.deadline);
    END IF;
    RETURN NULL;
END;
$trigger$;
CREATE TRIGGER press_legacy_author_credits AFTER UPDATE OF published ON press_production
FOR EACH ROW WHEN (NEW.published AND NOT OLD.published) EXECUTE FUNCTION press_legacy_author_credits();

CREATE VIEW press_public_bylines AS
SELECT id,universe,epoch,byline,desk,public_bio,'staff'::text AS kind,hired_at,dismissed_at,hired_at AS listed_at
FROM press_staff
UNION ALL
SELECT id,universe,epoch,byline,desk,NULL,CASE WHEN desk='archive' THEN 'archive' ELSE 'desk' END,NULL,NULL,first_at
FROM press_house_bylines;
