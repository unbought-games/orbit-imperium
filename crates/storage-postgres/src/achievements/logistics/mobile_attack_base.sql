SELECT contact.input, contact.object
FROM achievement_observations contact
JOIN achievement_observations launch
  ON launch.universe=contact.universe AND launch.epoch=contact.epoch AND launch.player=contact.player
 AND launch.kind='raid-launch' AND launch.object=contact.object AND launch.input=(contact.facts->>'launch')::uuid
WHERE contact.universe=$1 AND contact.epoch=$2 AND contact.player=$3 AND contact.kind='raid-contact'
  AND contact.facts->>'origin'=$4 AND launch.facts->>'origin'=$4
  AND launch.facts->>'at_least_100_military'='true'
  AND launch.at_ms>=$5 AND (launch.at_ms,launch.phase,launch.sequence)<(contact.at_ms,contact.phase,contact.sequence)
  AND contact.at_ms<=$6 AND $6::bigint BETWEEN $5 AND $5::bigint+259200000
  AND contact.facts->'origin_coordinates'->>'galaxy'=contact.facts->'coordinates'->>'galaxy'
  AND contact.facts->'origin_coordinates'->>'system'=contact.facts->'coordinates'->>'system'
ORDER BY contact.at_ms,contact.phase,contact.sequence LIMIT 1
