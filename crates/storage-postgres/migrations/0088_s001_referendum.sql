-- One clock and one serialization point for ballots, releases and stop/resume.
CREATE TABLE s001_referendum (
    universe uuid NOT NULL, epoch uuid NOT NULL,
    start_ms bigint NOT NULL CHECK (start_ms >= 0),
    stopped boolean NOT NULL DEFAULT false,
    withheld boolean NOT NULL DEFAULT false,
    PRIMARY KEY (universe,epoch),
    FOREIGN KEY (universe,epoch) REFERENCES s001_opening ON DELETE CASCADE
);

-- Keep the allocation and the historical vote if a member leaves. Only a
-- matching current human membership may act or receive ships.
CREATE TABLE s001_shares (
    universe uuid NOT NULL, epoch uuid NOT NULL, account uuid NOT NULL, player uuid NOT NULL,
    PRIMARY KEY (universe,epoch,account),
    UNIQUE (universe,epoch,player),
    FOREIGN KEY (universe,epoch) REFERENCES s001_referendum ON DELETE CASCADE
);

CREATE VIEW s001_captains AS
SELECT r.universe,r.epoch,m.account,m.player,
    EXISTS (SELECT FROM alliance_memberships a JOIN s001_opening_bell v USING(universe,epoch,alliance)
        WHERE (a.universe,a.epoch,a.player)=(r.universe,r.epoch,m.player)) AS sons
FROM s001_referendum r JOIN universes u ON (u.id,u.epoch)=(r.universe,r.epoch)
JOIN universe_memberships m ON m.universe=r.universe JOIN accounts ac ON ac.id=m.account
WHERE ac.password_hash NOT IN ('!machine','!campaign')
AND NOT EXISTS (SELECT FROM bot_participation b WHERE (b.universe,b.player)=(m.universe,m.player))
AND NOT EXISTS (SELECT FROM s001_opening_actors a WHERE (a.universe,a.epoch,a.player)=(r.universe,r.epoch,m.player))
AND EXISTS (SELECT FROM bodies b WHERE (b.universe,b.owner,b.kind)=(m.universe,m.player,'Planet'));

-- Private. A receipt is the committed vote, claim, or inventory change.
CREATE TABLE s001_reserve_events (
    universe uuid NOT NULL, epoch uuid NOT NULL, account uuid NOT NULL, player uuid NOT NULL,
    role text NOT NULL, choice text NOT NULL, at_ms bigint NOT NULL, sons boolean NOT NULL,
    source uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    planet uuid, coordinates text, quantity integer NOT NULL DEFAULT 1,
    PRIMARY KEY (universe,epoch,account,role),
    FOREIGN KEY (universe,epoch,account) REFERENCES s001_shares ON DELETE CASCADE,
    CHECK ((role='mandate' AND choice IN ('council','independent'))
        OR (role IN ('resolution','claim','delivery') AND choice IN ('freight','escorts'))),
    CHECK ((role='delivery')=(planet IS NOT NULL) AND (role='delivery')=(coordinates IS NOT NULL)),
    CHECK (quantity>0)
);

CREATE TABLE s001_referendum_dispatches (
    universe uuid NOT NULL, epoch uuid NOT NULL, scene text NOT NULL,
    recipient uuid NOT NULL, blocked boolean NOT NULL DEFAULT false, source uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    at_ms bigint NOT NULL,
    PRIMARY KEY (universe,epoch,scene,recipient),
    FOREIGN KEY (universe,epoch) REFERENCES s001_referendum ON DELETE CASCADE
);
