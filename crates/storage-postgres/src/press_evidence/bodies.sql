SELECT id,kind,facts FROM (
    SELECT b.id,lower(b.kind) AS kind,
        jsonb_strip_nulls(jsonb_build_object(
            'body',b.id,'name',b.name,'player',b.owner,'username',a.name,
            'coordinates',jsonb_build_object('galaxy',b.galaxy,'system',b.system,'position',b.position),
            'art_slot',CASE WHEN b.kind='Planet' THEN coalesce(appearance.art_slot,b.position) END,'parent',g.parent,'diameter_km',g.data->'diameter_km',
            'alliance',m.alliance,'alliance_name',alliance.name,'alliance_tag',alliance.tag)) AS facts
    FROM bodies b
    JOIN universe_memberships um ON um.universe=b.universe AND um.player=b.owner
    JOIN accounts a ON a.id=um.account
    LEFT JOIN body_appearances appearance ON appearance.body=b.id AND b.kind='Planet'
    LEFT JOIN moon_genesis g ON g.id=b.id AND g.universe=b.universe
    LEFT JOIN alliance_memberships m ON m.universe=b.universe AND m.epoch=$2 AND m.player=b.owner
    LEFT JOIN alliances alliance ON alliance.id=m.alliance
    WHERE b.universe=$1 AND (b.kind='Planet' OR g.parent IS NOT NULL)
      AND ($3::text IS NULL OR lower(b.kind)=$3)
      AND ($4::uuid IS NULL OR b.id=$4) AND ($5::uuid IS NULL OR b.owner=$5)
      AND ($6::uuid IS NULL OR m.alliance=$6)
      AND ($7::bigint IS NULL OR b.galaxy=$7) AND ($8::bigint IS NULL OR b.system=$8)
      AND ($9::bigint IS NULL OR b.position=$9) AND ($11::uuid IS NULL OR b.id>$11)
) bodies
WHERE ($10::text IS NULL OR strpos(lower(kind || ' Galaxy ' || facts::text),lower($10))>0)
ORDER BY id LIMIT $12
