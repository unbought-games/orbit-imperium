-- A printing commits its art assignment with the edition. Every replica competes
-- for the same lease; published text remains readable while the art desk works.
CREATE TABLE press_illustrations (
    edition uuid PRIMARY KEY REFERENCES press_editions(id) ON DELETE CASCADE,
    clipping uuid NOT NULL UNIQUE REFERENCES press_records(id) ON DELETE CASCADE,
    attempts integer NOT NULL DEFAULT 0,
    available_at timestamptz NOT NULL DEFAULT now(),
    lease_token uuid,
    last_failure text,
    asset_key text CHECK (asset_key ~ '^press/illustrations/[0-9a-f]{64}\.webp$'),
    alt text,
    caption text,
    CHECK ((asset_key IS NULL AND alt IS NULL AND caption IS NULL)
        OR (asset_key IS NOT NULL AND alt IS NOT NULL AND caption IS NOT NULL))
);
CREATE INDEX press_illustrations_pending ON press_illustrations(available_at,edition)
    WHERE asset_key IS NULL AND attempts < 3;
-- Upgrading a populated newsroom commissions only the current front page.
INSERT INTO press_illustrations (edition,clipping)
SELECT DISTINCT ON (e.universe) e.id, (e.edition #>> '{articles,0,id}')::uuid
FROM press_editions e JOIN universes u ON u.id=e.universe AND u.epoch=e.epoch
ORDER BY e.universe,e.number DESC;
