-- Each evaluation sees one committed snapshot of a single empire.
-- Fleet manifests are the surviving ships. Historical launch intents can include losses.
WITH owned AS (
    SELECT id,kind,galaxy,system,position FROM bodies WHERE universe=$1 AND owner=$2
), levels AS (
    SELECT b.*, coalesce(l.levels,'{}') AS levels FROM owned b
    LEFT JOIN LATERAL (
        SELECT jsonb_object_agg(building,level) AS levels FROM building_levels WHERE body=b.id AND level>0
    ) l ON true
), research AS (
    SELECT coalesce(jsonb_object_agg(research,level),'{}') AS levels FROM research_levels WHERE owner=$2
), dock AS (
    SELECT i.body,i.item->>'kind' AS kind,
           CASE i.item->>'id' WHEN 'Deathstar' THEN 'Dreadnought' ELSE i.item->>'id' END AS item,
           sum(i.count) AS n
    FROM inventories i WHERE i.owner=$2 AND i.count>0 GROUP BY 1,2,3
), active AS (
    SELECT data FROM mission_fleets WHERE universe=$1 AND owner=$2
    AND data->>'leg' IN ('Outbound','Returning','Holding')
), legacy AS (
    SELECT id,payload FROM fleets WHERE universe=$1 AND owner=$2 AND status IN ('Outbound','Returning')
), ships AS (
    SELECT item,sum(n) AS n FROM (
        SELECT item,n FROM dock WHERE kind='Ship'
        UNION ALL
        SELECT CASE s->>'ship_type' WHEN 'Deathstar' THEN 'Dreadnought' ELSE s->>'ship_type' END,
               (s->>'count')::numeric FROM active CROSS JOIN LATERAL jsonb_array_elements(data->'ships') s
        UNION ALL
        SELECT CASE s.ship_type WHEN 'Deathstar' THEN 'Dreadnought' ELSE s.ship_type END,s.count
        FROM legacy f JOIN fleet_ships s ON s.fleet=f.id
    ) holdings GROUP BY item
), per_body AS (
    SELECT b.*,coalesce(items,'{}') AS items FROM levels b
    LEFT JOIN LATERAL (SELECT jsonb_object_agg(item,n) AS items FROM dock WHERE body=b.id) d ON true
), planets AS (SELECT * FROM owned WHERE kind='Planet'),
systems AS (SELECT galaxy,system, array_agg(position) AS positions FROM planets GROUP BY galaxy,system),
flight_cargo AS (
    SELECT sum((c->>'metal')::numeric+(c->>'crystal')::numeric+(c->>'deuterium')::numeric) AS n
    FROM (SELECT data->'cargo' AS c FROM active WHERE data->>'leg'<>'Holding' UNION ALL SELECT payload FROM legacy) cargo
), producer AS (
    SELECT *,least(coalesce((levels->>'MetalMine')::bigint,0),coalesce((levels->>'CrystalMine')::bigint,0),
                   coalesce((levels->>'DeuteriumSynthesizer')::bigint,0)) AS mines,
             least(coalesce((levels->>'MetalStorage')::bigint,0),coalesce((levels->>'CrystalStorage')::bigint,0),
                   coalesce((levels->>'DeuteriumTank')::bigint,0)) AS storage FROM levels WHERE kind='Planet'
)
SELECT r.id FROM (VALUES
      ('convoy', 'SmallCargo', 100),
      ('freight-schedule', 'SmallCargo', 1000),
      ('rush-hour', 'SmallCargo', 10000),
      ('heavy-lifting', 'LargeCargo', 100),
      ('container-port', 'LargeCargo', 1000),
      ('everything-must-go', 'LargeCargo', 10000),
      ('flight-school', 'LightFighter', 10),
      ('crowded-skies', 'LightFighter', 100),
      ('a-thousand-little-problems', 'LightFighter', 1000),
      ('heavy-squadron', 'HeavyFighter', 10),
      ('punching-weight', 'HeavyFighter', 100),
      ('heavy-traffic', 'HeavyFighter', 1000),
      ('cruising-speed', 'Cruiser', 10),
      ('cruiser-division', 'Cruiser', 100),
      ('the-long-patrol', 'Cruiser', 1000),
      ('line-of-battle', 'Battleship', 10),
      ('admiralty-review', 'Battleship', 100),
      ('the-grand-fleet', 'Battleship', 1000),
      ('fast-wing', 'Battlecruiser', 10),
      ('flying-column', 'Battlecruiser', 100),
      ('rolling-thunder', 'Battlecruiser', 1000),
      ('bombing-run', 'Bomber', 10),
      ('bomb-group', 'Bomber', 100),
      ('forecast-calls-for-bombers', 'Bomber', 1000),
      ('wrecking-crew', 'Destroyer', 10),
      ('demolition-contract', 'Destroyer', 100),
      ('scheduled-for-demolition', 'Destroyer', 1000),
      ('salvage-company', 'Recycler', 10),
      ('secondhand-market', 'Recycler', 100),
      ('industrial-recovery', 'Recycler', 1000),
      ('listening-devices', 'EspionageProbe', 10),
      ('eyes-everywhere', 'EspionageProbe', 100),
      ('did-the-other-999-blink', 'EspionageProbe', 1000),
      ('moving-day', 'ColonyShip', 1),
      ('keeping-my-options-open', 'ColonyShip', 5),
      ('i-said-find-me-a-place', 'ColonyShip', 50),
      ('a-strongly-worded-letter', 'Dreadnought', 1),
      ('reply-all', 'Dreadnought', 100)
) r(id,item,minimum) JOIN ships USING(item) WHERE ships.n>=r.minimum AND 'ships'=ANY($3)
UNION ALL
SELECT r.id FROM (VALUES
      ('neighborhood-watch', 'RocketLauncher', 100),
      ('fireworks-permit', 'RocketLauncher', 1000),
      ('the-sky-is-spoken-for', 'RocketLauncher', 10000),
      ('porch-lights', 'LightLaser', 100),
      ('light-pollution', 'LightLaser', 1000),
      ('visible-from-orbit', 'LightLaser', 10000),
      ('high-beams', 'HeavyLaser', 10),
      ('floodlights', 'HeavyLaser', 100),
      ('artificial-daylight', 'HeavyLaser', 1000),
      ('rail-service', 'GaussCannon', 10),
      ('express-line', 'GaussCannon', 100),
      ('end-of-the-line', 'GaussCannon', 1000),
      ('charged-reception', 'IonCannon', 10),
      ('static-on-the-line', 'IonCannon', 100),
      ('electrical-storm', 'IonCannon', 1000),
      ('warm-welcome', 'PlasmaTurret', 10),
      ('hot-perimeter', 'PlasmaTurret', 100),
      ('bring-another-fleet', 'PlasmaTurret', 1000)
) r(id,item,minimum) WHERE 'inventory'=ANY($3) AND EXISTS (SELECT FROM dock JOIN owned ON owned.id=dock.body WHERE dock.kind='Defense' AND dock.item=r.item AND n>=r.minimum)
UNION ALL
SELECT r.id FROM (VALUES
      ('first-shift', 'MetalMine', 5, 1, 'Planet'),
      ('bedrock-contract', 'MetalMine', 15, 1, 'Planet'),
      ('the-deep-end', 'MetalMine', 30, 1, 'Planet'),
      ('clear-cut', 'CrystalMine', 5, 1, 'Planet'),
      ('crystal-works', 'CrystalMine', 15, 1, 'Planet'),
      ('glass-district', 'CrystalMine', 30, 1, 'Planet'),
      ('running-on-fumes', 'DeuteriumSynthesizer', 5, 1, 'Planet'),
      ('fill-her-up', 'DeuteriumSynthesizer', 15, 1, 'Planet'),
      ('fuel-country', 'DeuteriumSynthesizer', 30, 1, 'Planet'),
      ('first-light', 'SolarPlant', 5, 1, 'Planet'),
      ('day-shift', 'SolarPlant', 15, 1, 'Planet'),
      ('a-place-in-the-sun', 'SolarPlant', 30, 1, 'Planet'),
      ('dry-dock', 'Shipyard', 5, 1, 'Planet'),
      ('what-are-you-going-to-build-with-that', 'Shipyard', 12, 1, 'Planet'),
      ('overtime-approved', 'RoboticsFactory', 10, 1, 'Planet'),
      ('smaller-tools', 'NaniteFactory', 1, 1, 'Planet'),
      ('look-mom-it-took-the-same-time', 'NaniteFactory', 2, 1, 'Planet'),
      ('halving-is-crazy', 'NaniteFactory', 3, 1, 'Planet'),
      ('land-department', 'Terraformer', 1, 1, 'Planet'),
      ('more-planet-per-planet', 'Terraformer', 3, 1, 'Planet'),
      ('two-shifts', 'Shipyard', 8, 2, 'Planet'),
      ('distributed-manufacturing', 'NaniteFactory', 1, 3, 'Planet'),
      ('listening-post', 'SensorPhalanx', 1, 1, 'Moon'),
      ('long-ears', 'SensorPhalanx', 5, 1, 'Moon'),
      ('in-stereo', 'SensorPhalanx', 1, 2, 'Moon'),
      ('a-base-of-ones-own', 'LunarBase', 5, 1, 'Moon'),
      ('connecting-flights', 'JumpGate', 1, 2, 'Moon'),
      ('room-for-guests', 'AllianceDepot', 1, 1, 'Planet'),
      ('no-layovers', 'JumpGate', 1, 3, 'Moon')
) r(id,building,minimum,bodies,kind) WHERE 'buildings'=ANY($3) AND (SELECT count(*) FROM levels b WHERE b.kind=r.kind AND (b.levels->>r.building)::bigint>=r.minimum)>=r.bodies
UNION ALL
SELECT r.id FROM (VALUES
      ('ignition', 'CombustionDrive', 6),
      ('second-gear', 'ImpulseDrive', 5),
      ('a-shortcut-through-physics', 'HyperspaceDrive', 6),
      ('desk-space', 'ComputerTechnology', 8),
      ('the-whole-floor', 'ComputerTechnology', 16),
      ('listening-carefully', 'EspionageTechnology', 8),
      ('through-the-walls', 'EspionageTechnology', 16),
      ('peer-review', 'IntergalacticResearchNetwork', 1),
      ('a-very-heavy-idea', 'GravitonTechnology', 1)
) r(id,key,minimum),research WHERE 'research'=ANY($3) AND (research.levels->>r.key)::bigint>=r.minimum
UNION ALL
SELECT 'second-address' WHERE ('bodies'=ANY($3)) AND (SELECT count(*) FROM planets)>=2
UNION ALL
SELECT 'third-place' WHERE ('bodies'=ANY($3)) AND (SELECT count(*) FROM planets)>=3
UNION ALL
SELECT 'five-addresses-one-inbox' WHERE ('bodies'=ANY($3)) AND (SELECT count(*) FROM planets)>=5
UNION ALL
SELECT 'eight-forwarding-addresses' WHERE ('bodies'=ANY($3)) AND (SELECT count(*) FROM planets)>=8
UNION ALL
SELECT 'worlds-by-the-dozen' WHERE ('bodies'=ANY($3)) AND (SELECT count(*) FROM planets)>=12
UNION ALL
SELECT 'out-of-town' WHERE ('bodies'=ANY($3)) AND (SELECT count(*) FROM systems)>=2
UNION ALL
SELECT 'branch-offices' WHERE ('bodies'=ANY($3)) AND (SELECT count(*) FROM systems)>=3
UNION ALL
SELECT 'your-own-constellation' WHERE ('bodies'=ANY($3)) AND (SELECT count(*) FROM systems)>=5
UNION ALL
SELECT 'next-door' WHERE ('bodies'=ANY($3)) AND EXISTS (SELECT FROM systems WHERE cardinality(positions)>=2)
UNION ALL
SELECT 'all-my-eggs-one-basket' WHERE ('bodies'=ANY($3)) AND EXISTS (SELECT FROM systems WHERE cardinality(positions)>=5)
UNION ALL
SELECT 'sunward' WHERE ('bodies'=ANY($3)) AND EXISTS (SELECT FROM planets WHERE position BETWEEN 1 AND 3)
UNION ALL
SELECT 'far-from-the-lamp' WHERE ('bodies'=ANY($3)) AND EXISTS (SELECT FROM planets WHERE position BETWEEN 13 AND 15)
UNION ALL
SELECT 'both-ends-of-the-thermometer' WHERE ('bodies'=ANY($3)) AND EXISTS (SELECT FROM planets WHERE position BETWEEN 1 AND 3) AND EXISTS (SELECT FROM planets WHERE position BETWEEN 13 AND 15)
UNION ALL
SELECT 'creature-of-habit' WHERE ('bodies'=ANY($3)) AND EXISTS (SELECT FROM planets p JOIN planets q USING (galaxy,position) JOIN planets r USING (galaxy,position)
        WHERE q.system=p.system+1 AND r.system=p.system+2)
UNION ALL
SELECT 'four-corners' WHERE ('bodies'=ANY($3)) AND EXISTS (SELECT FROM systems p JOIN systems q ON (p.galaxy,p.system)<(q.galaxy,q.system)
        WHERE (SELECT count(*) FROM unnest(p.positions) pos WHERE pos=ANY(q.positions))>=2)
UNION ALL
SELECT 'satellite-office' WHERE ('bodies'=ANY($3)) AND EXISTS (SELECT FROM owned WHERE kind='Moon')
UNION ALL
SELECT 'two-moons-rising' WHERE ('bodies'=ANY($3)) AND (SELECT count(*) FROM owned WHERE kind='Moon')>=2
UNION ALL
SELECT 'the-night-shift' WHERE ('buildings'=ANY($3)) AND EXISTS (SELECT FROM producer WHERE (levels->>'SolarPlant')::numeric>=1 AND (levels->>'FusionReactor')::numeric>=1)
UNION ALL
SELECT 'balanced-books' WHERE ('buildings'=ANY($3)) AND EXISTS (SELECT FROM producer WHERE mines>=15)
UNION ALL
SELECT 'room-to-grow' WHERE ('buildings'=ANY($3)) AND EXISTS (SELECT FROM producer WHERE storage>=5)
UNION ALL
SELECT 'everything-has-a-place' WHERE ('buildings'=ANY($3)) AND EXISTS (SELECT FROM producer WHERE storage>=10)
UNION ALL
SELECT 'all-stations' WHERE ('buildings'=ANY($3)) AND EXISTS (SELECT FROM producer WHERE (levels->>'Shipyard')::numeric>=12 AND (levels->>'RoboticsFactory')::numeric>=10 AND (levels->>'ResearchLab')::numeric>=10)
UNION ALL
SELECT 'independent-operator' WHERE ('buildings'=ANY($3)) AND EXISTS (SELECT FROM producer WHERE mines>=20 AND (levels->>'Shipyard')::numeric>=10 AND (levels->>'ResearchLab')::numeric>=10)
UNION ALL
SELECT 'civic-infrastructure' WHERE ('buildings'=ANY($3)) AND (SELECT count(*) FROM producer WHERE mines>=15)>=4
UNION ALL
SELECT 'company-towns' WHERE ('buildings'=ANY($3)) AND EXISTS (SELECT FROM producer a,producer b,producer c WHERE a.id<>b.id AND b.id<>c.id AND a.id<>c.id
        AND (a.levels->>'MetalMine')::bigint>=30 AND (b.levels->>'CrystalMine')::bigint>=30 AND (c.levels->>'DeuteriumSynthesizer')::bigint>=30)
UNION ALL
SELECT 'tenure-track' WHERE ('research'=ANY($3) OR 'buildings'=ANY($3)) AND (SELECT count(*) FROM producer WHERE (levels->>'ResearchLab')::numeric>=10)>=3 AND EXISTS (SELECT FROM research WHERE (levels->>'IntergalacticResearchNetwork')::numeric>=2)
UNION ALL
SELECT 'applied-physics' WHERE ('research'=ANY($3)) AND EXISTS (SELECT FROM research WHERE (levels->>'LaserTechnology')::numeric>=5 AND (levels->>'IonTechnology')::numeric>=5 AND (levels->>'PlasmaTechnology')::numeric>=5)
UNION ALL
SELECT 'mutual-insurance' WHERE ('research'=ANY($3)) AND EXISTS (SELECT FROM research WHERE (levels->>'WeaponsTechnology')::numeric>=10 AND (levels->>'ShieldingTechnology')::numeric>=10 AND (levels->>'ArmourTechnology')::numeric>=10)
UNION ALL
SELECT 'under-the-dome' WHERE 'inventory'=ANY($3) AND EXISTS (
    SELECT FROM per_body WHERE kind='Planet' AND items ?& ARRAY['LargeShieldDome','SmallShieldDome']
)
UNION ALL
SELECT 'layer-cake' WHERE 'inventory'=ANY($3) AND EXISTS (
    SELECT FROM dock d JOIN owned ON owned.id=d.body WHERE d.kind='Defense' AND n>=10
        AND item IN ('RocketLauncher','LightLaser','HeavyLaser','GaussCannon','IonCannon','PlasmaTurret')
    GROUP BY d.body HAVING count(*)=6
)
UNION ALL
SELECT 'solar-array' WHERE ('inventory'=ANY($3)) AND EXISTS (SELECT FROM per_body WHERE kind='Planet' AND (items->>'SolarSatellite')::numeric>=100)
UNION ALL
SELECT 'fleet-museum' WHERE 'inventory'=ANY($3) AND EXISTS (
    SELECT FROM per_body WHERE kind='Planet' AND items ?& ARRAY[
        'SmallCargo','LargeCargo','LightFighter','HeavyFighter','Cruiser','Battleship',
        'Battlecruiser','Bomber','Destroyer','Recycler','EspionageProbe','ColonyShip','Dreadnought'
    ]
)
UNION ALL
SELECT 'ship-of-the-line' WHERE ('ships'=ANY($3)) AND (SELECT count(*) FROM ships WHERE item IN ('Cruiser','Battleship','Battlecruiser','Destroyer') AND n>=1)=4
UNION ALL
SELECT 'hand-luggage' WHERE ('cargo'=ANY($3)) AND EXISTS (SELECT FROM flight_cargo WHERE n>=100000000000)
UNION ALL
SELECT 'checked-baggage' WHERE ('cargo'=ANY($3)) AND EXISTS (SELECT FROM flight_cargo WHERE n>=1000000000000)
UNION ALL
SELECT 'the-economy-is-in-transit' WHERE ('cargo'=ANY($3)) AND EXISTS (SELECT FROM flight_cargo WHERE n>=10000000000000)
UNION ALL
SELECT 'company' WHERE ('alliance'=ANY($3)) AND EXISTS (SELECT FROM alliance_memberships me JOIN alliance_memberships peer USING(alliance)
        WHERE me.universe=$1 AND me.player=$2 AND peer.player<>me.player)
