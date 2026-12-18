-- Whole resources. Only the engine/body checkpoint uses micro units.
ALTER TABLE s001_opening_actors DROP CONSTRAINT s001_opening_actors_role_check,
 ADD CHECK (role IN ('tern','recruiter','civilian'));

CREATE TABLE s001_keel_schedule (
 universe uuid, epoch uuid, preview_at bigint NOT NULL CHECK(preview_at >= 0),
 freight_at bigint CHECK(freight_at >= preview_at AND freight_at <= 1798988400000),
 paused boolean NOT NULL DEFAULT false,
 PRIMARY KEY(universe,epoch),
 FOREIGN KEY(universe,epoch) REFERENCES s001_opening ON DELETE CASCADE
);
CREATE TABLE s001_keel (
 universe uuid, epoch uuid, planet uuid NOT NULL UNIQUE, civilian uuid NOT NULL,
 preview_at bigint NOT NULL, bill jsonb, battery jsonb NOT NULL, duration_ms bigint NOT NULL,
 batch uuid UNIQUE, finishes_at bigint,
 PRIMARY KEY(universe,epoch),
 FOREIGN KEY(universe,epoch) REFERENCES s001_keel_schedule ON DELETE CASCADE
);
-- The draw owner publishes only after durably committing its secret.
CREATE TABLE s001_keel_publication (
 universe uuid, epoch uuid, planet uuid NOT NULL, bill jsonb NOT NULL,
 odds jsonb NOT NULL CHECK(jsonb_typeof(odds)='object' AND odds ?& ARRAY['emergency','seaworthy','route','shielding','fuel','defended','bell','relay']),
 commitment text NOT NULL CHECK(commitment ~ '^[0-9a-f]{64}$'), published_at bigint NOT NULL,
 PRIMARY KEY(universe,epoch),
 FOREIGN KEY(universe,epoch) REFERENCES s001_keel ON DELETE CASCADE
);
CREATE VIEW s001_keel_gate AS
 SELECT k.*,s.freight_at,s.paused,p.odds,p.commitment,
 (s001_opening_beat(k.universe,k.epoch)='salvage' AND s001_opening_now(o.rehearsal_ms)>=k.preview_at) AS visible,
 coalesce(NOT s.paused AND p.published_at<=s.freight_at
 AND s001_opening_now(o.rehearsal_ms) BETWEEN s.freight_at AND 1798988400000
 AND s001_opening_beat(k.universe,k.epoch)='salvage',false) AS freight_open
 FROM s001_keel k JOIN s001_keel_schedule s USING(universe,epoch)
 JOIN s001_opening o USING(universe,epoch)
 JOIN bodies b ON (b.universe,b.id,b.owner)=(k.universe,k.planet,k.civilian)
 LEFT JOIN s001_keel_publication p ON (p.universe,p.epoch,p.planet,p.bill)=(k.universe,k.epoch,k.planet,k.bill);

CREATE TABLE s001_keel_deliveries (
 universe uuid NOT NULL, epoch uuid NOT NULL, fleet uuid PRIMARY KEY, player uuid NOT NULL, planet uuid NOT NULL,
 at_ms bigint NOT NULL, purpose text NOT NULL CHECK(purpose IN ('ark','defenses')),
 accepted jsonb NOT NULL, returned jsonb NOT NULL, report uuid NOT NULL UNIQUE, shift_ms bigint,
 FOREIGN KEY(universe,epoch) REFERENCES s001_keel ON DELETE CASCADE
);
CREATE TABLE s001_keel_lots (
 fleet uuid REFERENCES s001_keel_deliveries ON DELETE CASCADE,
 resource text CHECK(resource IN ('metal','crystal','deuterium')),
 waiting bigint NOT NULL CHECK(waiting>=0), installed bigint NOT NULL DEFAULT 0 CHECK(installed>=0),
 PRIMARY KEY(fleet,resource)
);
CREATE VIEW s001_keel_totals AS
 SELECT universe,epoch,purpose,resource,sum(waiting)::bigint waiting,sum(installed)::bigint installed
 FROM s001_keel_deliveries JOIN s001_keel_lots USING(fleet)
 GROUP BY universe,epoch,purpose,resource;

CREATE TABLE s001_keel_actions (
 universe uuid, epoch uuid, source uuid, player uuid, role text, at_ms bigint NOT NULL,
 side text NOT NULL, human boolean NOT NULL, target uuid NOT NULL, effect jsonb NOT NULL,
 PRIMARY KEY(universe,epoch,source,player,role),
 FOREIGN KEY(universe,epoch) REFERENCES s001_keel ON DELETE CASCADE
);
CREATE FUNCTION s001_keel_record(u uuid,e uuid,src uuid,who uuid,job text,t bigint,dest uuid,result jsonb)
RETURNS void LANGUAGE sql AS $$
 INSERT INTO s001_keel_actions
 SELECT u,e,src,who,job,t,
 CASE WHEN EXISTS(SELECT FROM alliance_affiliation_history h JOIN s001_opening_bell b USING(universe,epoch,alliance)
 WHERE (h.universe,h.epoch,h.player)=(u,e,who) AND h.valid_from<=t AND (h.valid_until IS NULL OR h.valid_until>t))
 THEN 'sons' ELSE 'independent' END,
 NOT EXISTS(SELECT FROM bot_participation WHERE universe=u AND player=who)
 AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE universe=u AND epoch=e AND player=who),
 dest,result ON CONFLICT DO NOTHING
$$;

CREATE VIEW s001_keel_stock AS
 SELECT k.*, coalesce(a.waiting,'{}') AS dock,coalesce(a.installed,'{}') AS installed,
 coalesce(d.waiting,'{}') AS sponsored, a.next_shift
 FROM s001_keel_gate k
 LEFT JOIN LATERAL (
    SELECT jsonb_object_agg(resource,waiting) waiting,jsonb_object_agg(resource,installed) installed,
           (SELECT min(shift_ms) FROM s001_keel_deliveries j JOIN s001_keel_lots l USING(fleet)
            WHERE (j.universe,j.epoch)=(k.universe,k.epoch) AND l.waiting>0) next_shift
    FROM s001_keel_totals t WHERE (t.universe,t.epoch,t.purpose)=(k.universe,k.epoch,'ark')
 ) a ON true
 LEFT JOIN LATERAL (
    SELECT jsonb_object_agg(resource,waiting) waiting
    FROM s001_keel_totals t WHERE (t.universe,t.epoch,t.purpose)=(k.universe,k.epoch,'defenses')
 ) d ON true;
