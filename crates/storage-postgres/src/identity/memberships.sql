SELECT m.universe, m.player, u.name, COALESCE(p.player_access, '{}') AS player_access
FROM universe_memberships m
JOIN universes u ON u.id = m.universe
LEFT JOIN universe_policies_v2 p ON p.universe = m.universe
WHERE m.account = $1
ORDER BY m.universe
