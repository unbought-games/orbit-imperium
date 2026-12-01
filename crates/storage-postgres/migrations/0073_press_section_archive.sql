-- Printed section labels retain their original spelling. All editions with the
-- same trimmed, case-insensitive label share one public archive.
CREATE FUNCTION press_section_key(label text) RETURNS text
LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
RETURN lower(regexp_replace(label, '^[[:space:]]+|[[:space:]]+$', '', 'g'));

CREATE INDEX press_clippings_section_archive
    ON press_records (universe, press_section_key(data #>> '{article,section}'), at_ms DESC, id DESC)
    WHERE kind = 'Clipping';

CREATE VIEW press_section_articles AS
SELECT r.universe, r.id, e.id AS edition, e.number AS edition_number, r.at_ms AS published_at,
       r.data #>> '{article,headline}' AS headline, r.data #>> '{article,byline}' AS byline,
       r.data #>> '{article,section}' AS section
FROM press_records r
JOIN press_editions e ON e.id = (r.data #>> '{article,edition}')::uuid
    AND (e.universe,e.epoch) = (r.universe,r.epoch)
WHERE r.kind = 'Clipping';
