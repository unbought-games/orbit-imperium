-- Operator-only draw material. Never join this row into a public projection.
CREATE TABLE s001_ark_draw (
 universe uuid, epoch uuid, seed text NOT NULL,
 PRIMARY KEY(universe,epoch),
 FOREIGN KEY(universe,epoch) REFERENCES s001_keel ON DELETE CASCADE
);
REVOKE ALL ON s001_ark_draw FROM PUBLIC;

CREATE TABLE s001_ark_events (
 universe uuid, epoch uuid, kind text CHECK(kind IN ('defended','damage','repair','bell')),
 source uuid, at_ms bigint NOT NULL CHECK(at_ms < 1799006400000),
 PRIMARY KEY(universe,epoch,kind,source),
 FOREIGN KEY(universe,epoch) REFERENCES s001_keel_publication ON DELETE CASCADE
);

CREATE TABLE s001_ark_result (
 universe uuid, epoch uuid, outcome jsonb NOT NULL,
 PRIMARY KEY(universe,epoch),
 FOREIGN KEY(universe,epoch) REFERENCES s001_keel_publication ON DELETE CASCADE
);

-- Four complete banks apiece, each costing 5% of the base hold, rounded up.
CREATE FUNCTION s001_ark_terms(b jsonb) RETURNS jsonb LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT jsonb_build_object('emergency',5,'seaworthy',45,'route',10,'shielding',10,
    'fuel',10,'defended',5,'bell',10,'relay',-4,'banks',4,'step',2.5,'max_offline',3,
    'shield_cost',((b->>'crystal')::bigint+19)/20,'fuel_cost',((b->>'deuterium')::bigint+19)/20,
    'dock',1798988400000,'shift',1798999200000,'launch',1799006400000)
$$;
CREATE FUNCTION s001_ark_prefix(u uuid,e uuid,p uuid,b jsonb) RETURNS text LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT 'ark-v1|'||u||'|'||e||'|'||p||'|'||b::text||'|'||s001_ark_terms(b)::text||'|'
$$;
CREATE FUNCTION s001_ark_hash(v text) RETURNS text LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT encode(sha256(convert_to(v,'UTF8')),'hex')
$$;
CREATE VIEW s001_ark_verified AS
 SELECT p.*,s001_ark_prefix(p.universe,p.epoch,p.planet,p.bill) prefix
 FROM s001_keel_publication p JOIN s001_ark_draw d USING(universe,epoch)
 WHERE p.odds=s001_ark_terms(p.bill)
 AND p.commitment=s001_ark_hash(s001_ark_prefix(p.universe,p.epoch,p.planet,p.bill)||d.seed);

-- A missing or changed draw closes new orders even after scheduling.
CREATE OR REPLACE VIEW s001_keel_gate AS
 SELECT k.*,s.freight_at,s.paused,p.odds,p.commitment,
 (s001_opening_beat(k.universe,k.epoch)='salvage' AND s001_opening_now(o.rehearsal_ms)>=k.preview_at) AS visible,
 coalesce(NOT s.paused AND p.published_at<=s.freight_at
 AND s001_opening_now(o.rehearsal_ms) BETWEEN s.freight_at AND 1798988400000
 AND s001_opening_beat(k.universe,k.epoch)='salvage',false) AS freight_open
 FROM s001_keel k JOIN s001_keel_schedule s USING(universe,epoch)
 JOIN s001_opening o USING(universe,epoch)
 JOIN bodies b ON (b.universe,b.id,b.owner)=(k.universe,k.planet,k.civilian)
 LEFT JOIN s001_ark_verified p ON (p.universe,p.epoch,p.planet,p.bill)=(k.universe,k.epoch,k.planet,k.bill);

-- Physical delivery always uses the same ceilings, even during a pause.
CREATE FUNCTION s001_ark_capacity(b jsonb) RETURNS jsonb LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT b || jsonb_build_object('crystal',(b->>'crystal')::bigint+4*(s001_ark_terms(b)->>'shield_cost')::bigint,
    'deuterium',(b->>'deuterium')::bigint+4*(s001_ark_terms(b)->>'fuel_cost')::bigint)
$$;

-- Derive both values from installed lots only. No raw body inventory or
-- battery payments enter the calculation. The launch command freezes this row.
CREATE VIEW s001_ark_forecast AS
 WITH inputs AS (
 SELECT k.universe,k.epoch,k.installed,k.bill,k.odds,k.planet,k.commitment,v.prefix,v.published_at,
    s001_ark_capacity(k.bill) capacity,
    (SELECT count(*) FROM s001_salvage_fixes f JOIN s001_salvage_surveys s USING(fleet)
      WHERE (f.universe,f.epoch)=(k.universe,k.epoch) AND s.settled_at<1799006400000) fixes,
    coalesce((k.installed->>'metal')::bigint,0)-(k.bill->>'metal')::bigint frame,
    coalesce((k.installed->>'crystal')::bigint,0)-(k.bill->>'crystal')::bigint crystal,
    coalesce((k.installed->>'deuterium')::bigint,0)-(k.bill->>'deuterium')::bigint fuel,
    ev.*
 FROM s001_keel_stock k JOIN s001_ark_verified v USING(universe,epoch,planet,bill,commitment)
 CROSS JOIN LATERAL (
    SELECT coalesce(bool_or(kind='defended'),false) defended,
      coalesce(bool_or(kind='bell'),false) bell,
      count(*) FILTER(WHERE kind='damage')-count(*) FILTER(WHERE kind='repair') offline,
      coalesce(jsonb_agg(jsonb_build_object('kind',kind,'at',at_ms) ORDER BY at_ms,source),'[]') events
    FROM s001_ark_events a WHERE (a.universe,a.epoch)=(k.universe,k.epoch)
 ) ev
 ), work AS (
 SELECT *, least(frame,crystal,fuel)>=0 complete,
    least(4,greatest(0,crystal)/(odds->>'shield_cost')::bigint) shields,
    least(4,greatest(0,fuel)/(odds->>'fuel_cost')::bigint) tanks
 FROM inputs
 ), score AS (
 SELECT *,4500+250*(fixes+shields+tanks)+500*defended::int+1000*bell::int
     -400*least(3,greatest(0,offline)) potential FROM work
 )
 SELECT universe,epoch,CASE WHEN complete THEN potential ELSE 500 END chance,
   to_jsonb(score)-'universe'-'epoch'-'frame'-'crystal'-'fuel' facts
 FROM score;

-- Multiple encounters may defend the yard, but only the original Bell can fall.
CREATE UNIQUE INDEX s001_ark_one_bell ON s001_ark_events(universe,epoch) WHERE kind='bell';
