-- The yards have their own clock and electorate, independent of any ballot.
CREATE TABLE s001_mobilization (
    universe uuid NOT NULL, epoch uuid NOT NULL,
    start_ms bigint NOT NULL CHECK (start_ms>=0 AND start_ms<1799006400000),
    kits bigint NOT NULL CHECK (kits BETWEEN 1 AND 100000),
    stopped boolean NOT NULL DEFAULT false, withheld boolean NOT NULL DEFAULT false,
    PRIMARY KEY(universe,epoch),
    FOREIGN KEY(universe,epoch) REFERENCES s001_opening ON DELETE CASCADE
);

CREATE VIEW s001_industrial_crews AS
SELECT r.universe,r.epoch,m.account,m.player,
    EXISTS (SELECT FROM alliance_memberships a JOIN s001_opening_bell v USING(universe,epoch,alliance)
        WHERE (a.universe,a.epoch,a.player)=(r.universe,r.epoch,m.player)) AS sons
FROM s001_salvage r JOIN universes u ON (u.id,u.epoch)=(r.universe,r.epoch)
JOIN universe_memberships m ON m.universe=r.universe JOIN accounts ac ON ac.id=m.account
WHERE ac.password_hash NOT IN ('!machine','!campaign')
AND NOT EXISTS (SELECT FROM bot_participation b WHERE (b.universe,b.player)=(m.universe,m.player))
AND NOT EXISTS (SELECT FROM s001_opening_actors a WHERE (a.universe,a.epoch,a.player)=(r.universe,r.epoch,m.player))
AND EXISTS (SELECT FROM bodies b WHERE (b.universe,b.owner,b.kind)=(m.universe,m.player,'Planet'));

CREATE TABLE s001_nanites (
    universe uuid NOT NULL, epoch uuid NOT NULL, account uuid NOT NULL, player uuid NOT NULL,
    planet uuid NOT NULL, source uuid NOT NULL UNIQUE, sons boolean NOT NULL,
    at_ms bigint NOT NULL, receipt jsonb NOT NULL,
    PRIMARY KEY(universe,epoch,account),
    FOREIGN KEY(universe,epoch) REFERENCES s001_mobilization ON DELETE CASCADE
);

CREATE TABLE s001_supply (
    universe uuid NOT NULL, epoch uuid NOT NULL, account uuid NOT NULL, player uuid NOT NULL,
    attempt uuid NOT NULL, planet uuid NOT NULL, rebuild boolean NOT NULL, sons boolean NOT NULL,
    ordered_at bigint NOT NULL, due_at bigint NOT NULL, missing_satellites bigint NOT NULL CHECK(missing_satellites>0),
    delivered_at bigint, cargo jsonb, delivery_sons boolean, source uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    PRIMARY KEY(universe,epoch,rebuild), UNIQUE(universe,epoch,attempt),
    FOREIGN KEY(universe,epoch) REFERENCES s001_mobilization ON DELETE CASCADE,
    CHECK ((cargo IS NULL)=(delivered_at IS NULL) AND delivered_at>=due_at)
);

-- Called by the volunteer transaction, never by briefing reads. Lock against
-- concurrent requests and operator stop. Only an identical attempt may replay.
CREATE FUNCTION s001_order_supply(u uuid,e uuid,a uuid,p uuid,b uuid,recovery boolean,missing bigint,ms bigint)
RETURNS bigint LANGUAGE plpgsql AS $$
DECLARE due bigint; accepting boolean;
BEGIN
    -- A pause gates new commitments and deliveries, never an existing receipt.
    SELECT NOT stopped AND ms>=start_ms AND ms<1799006400000 INTO accepting
        FROM s001_mobilization WHERE (universe,epoch)=(u,e) FOR UPDATE;
    IF NOT FOUND THEN RETURN NULL; END IF;
    SELECT due_at INTO due FROM s001_supply WHERE (universe,epoch,attempt,player,planet,rebuild)=(u,e,a,p,b,recovery);
    IF FOUND THEN RETURN due; END IF;
    IF accepting IS NOT TRUE OR s001_opening_beat(u,e) IS DISTINCT FROM 'salvage' THEN RETURN NULL; END IF;
    due := ((ms+7199999)/3600000)*3600000;
    IF due>=1799006400000 OR missing<=0 OR (recovery AND NOT EXISTS (
        SELECT FROM s001_supply WHERE (universe,epoch)=(u,e) AND NOT rebuild AND delivered_at IS NOT NULL
    )) THEN RETURN NULL; END IF;
    INSERT INTO s001_supply(universe,epoch,account,player,attempt,planet,rebuild,sons,ordered_at,due_at,missing_satellites)
        SELECT u,e,c.account,p,a,b,recovery,c.sons,ms,due,missing FROM s001_industrial_crews c
        WHERE (c.universe,c.epoch,c.player)=(u,e,p)
        AND EXISTS (SELECT FROM bodies WHERE (universe,owner,id,kind)=(u,p,b,'Planet'))
        ON CONFLICT DO NOTHING;
    IF FOUND THEN RETURN due; END IF;
    RETURN NULL;
END $$;
