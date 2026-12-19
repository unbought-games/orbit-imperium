-- No row, no watch. A stop closes admission but leaves real flights intact.
CREATE TABLE s001_lighthouse (
    universe uuid NOT NULL, epoch uuid NOT NULL, start_ms bigint NOT NULL, end_ms bigint NOT NULL,
    stopped boolean NOT NULL DEFAULT false, base uuid, wave bigint NOT NULL DEFAULT 0, next_pass bigint,
    reserve uuid, deploy_source uuid UNIQUE, deploy_at bigint, reinforcement uuid, refused boolean NOT NULL DEFAULT false,
    PRIMARY KEY(universe,epoch), CHECK (end_ms>start_ms AND start_ms>=0),
    FOREIGN KEY(universe,epoch) REFERENCES s001_opening ON DELETE CASCADE
);
CREATE FUNCTION s001_lighthouse_active(u uuid,e uuid) RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT EXISTS (SELECT FROM s001_lighthouse w JOIN s001_opening o USING(universe,epoch)
        WHERE (universe,epoch)=(u,e) AND NOT stopped AND s001_opening_beat(u,e)='salvage'
        AND s001_opening_now(o.rehearsal_ms)>=start_ms AND s001_opening_now(o.rehearsal_ms)<end_ms)
$$;
CREATE VIEW s001_lighthouse_worlds AS
 SELECT b.universe,v.epoch,b.owner player,b.id planet,
    EXISTS(SELECT FROM research_levels WHERE owner=b.owner AND research='GravitonTechnology' AND level>0) AS earned,
    EXISTS(SELECT FROM alliance_memberships WHERE (universe,epoch,player,alliance)=(b.universe,v.epoch,b.owner,v.alliance)) AS sons,
    EXISTS(SELECT FROM building_levels WHERE body=b.id AND building='ResearchLab' AND level>=12) AS lab
 FROM bodies b JOIN s001_opening_bell v ON b.universe=v.universe
 JOIN player_policies p ON (p.universe,p.id)=(b.universe,b.owner)
 JOIN universe_memberships m ON (m.universe,m.player)=(b.universe,b.owner)
 JOIN accounts ac ON ac.id=m.account
 WHERE ac.password_hash NOT IN ('!machine','!campaign') AND b.kind='Planet' AND p.data->>'lifecycle'='Active' AND p.data->>'vacation'='false'
 AND NOT EXISTS(SELECT FROM s001_opening_actors a WHERE (a.universe,a.epoch,a.player)=(b.universe,v.epoch,b.owner))
 AND NOT EXISTS(SELECT FROM bot_participation WHERE universe=b.universe AND player=b.owner);

CREATE TABLE s001_lighthouse_attempts(
    id uuid PRIMARY KEY, universe uuid NOT NULL, epoch uuid NOT NULL, player uuid NOT NULL, planet uuid NOT NULL,
    started_at bigint NOT NULL, published boolean NOT NULL DEFAULT false, distress boolean NOT NULL DEFAULT false,
    ended_at bigint, batch uuid, strike uuid UNIQUE, report uuid UNIQUE, outcome text, warned boolean NOT NULL DEFAULT false,
    next_probe bigint NOT NULL, summary jsonb,
    FOREIGN KEY(universe,epoch) REFERENCES s001_lighthouse ON DELETE CASCADE
);
CREATE UNIQUE INDEX s001_array_watch ON s001_lighthouse_attempts(universe,epoch,planet) WHERE ended_at IS NULL;
CREATE TABLE s001_lighthouse_orders (
    source uuid PRIMARY KEY, attempt uuid NOT NULL REFERENCES s001_lighthouse_attempts ON DELETE CASCADE,
    admitted uuid UNIQUE, attack boolean NOT NULL, intent jsonb NOT NULL, expires bigint NOT NULL, result uuid UNIQUE, rejected boolean NOT NULL DEFAULT false
);
CREATE UNIQUE INDEX s001_one_strike ON s001_lighthouse_orders(attempt) WHERE attack AND NOT rejected;
CREATE TABLE s001_lighthouse_service (
    universe uuid NOT NULL,epoch uuid NOT NULL,attempt uuid NOT NULL REFERENCES s001_lighthouse_attempts ON DELETE CASCADE,
    source uuid NOT NULL,player uuid NOT NULL,at_ms bigint NOT NULL,role text NOT NULL,sons boolean NOT NULL,
    PRIMARY KEY(attempt,source,player,role)
);
