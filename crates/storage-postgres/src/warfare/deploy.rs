//! Separate one-shot receipts: occupying new colonies cannot change an attack
//! on Vigil, but even a cargo pilot joining at Vigil could change that battle.
use super::*;
use crate::salvage::seed::edit;
use ShipType::{Battleship, Cruiser, EspionageProbe, LargeCargo, LightFighter, SmallCargo};
use command::Target;
use orbit_engine::world_edit::coordinate_label;

impl PgStore {
    pub(super) async fn warfare_install(&self, p: Post) -> Result<()> {
        self.stage_relief(p, false).await
    }

    pub(super) async fn warfare_vigil(&self, p: Post) -> Result<()> {
        self.stage_relief(p, true).await
    }

    async fn stage_relief(&self, p: Post, delayed: bool) -> Result<()> {
        let (u, e) = (p.b.universe, p.b.epoch);
        if p.b.player != vigil_recruiter(u, e) {
            return Err("unexpected relief owner".into());
        }
        let mut tx = self.begin_unlocked(&self.pool).await?;
        // Avoid taking the exclusive world gate on every worker tick of a siege.
        if delayed && inbound(&mut tx, p).await? {
            return Ok(());
        }
        crate::pools::world_edit_gate(&mut tx, true).await?;
        let at = crate::ordering::now(&mut tx).await?;
        let ready: Option<i64> = sqlx::query_scalar(
            "SELECT greatest(0,21-(s001_opening_now(o.rehearsal_ms)-o.salvage_ms)/28800000)
             FROM s001_warfare w JOIN s001_opening o USING(universe,epoch)
             WHERE (w.universe,w.epoch)=($1,$2) AND s001_warfare_active($1,$2)
             AND w.vigil_at IS NULL AND (w.installed_at IS NOT NULL)=$4
             AND (NOT $4 OR w.relief ? 'Ash Depot')
             AND NOT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms<=$3)
             FOR UPDATE OF w",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(at)
        .bind(delayed)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(shifts) = ready else { return Ok(()) };
        let stage_vigil = !inbound(&mut tx, p).await?;
        if delayed && !stage_vigil {
            return Ok(());
        }
        crate::binding::check_read(&mut tx, p.b).await?;
        opening_bell::authorize_order(&mut tx, p.b, "recruiter").await?;
        let user: String = sqlx::query_scalar(
            "SELECT a.name FROM s001_opening_bell v JOIN accounts a ON a.id=$6
             JOIN bodies b ON (b.universe,b.owner,b.id)=(v.universe,v.recruiter,v.vigil)
             JOIN alliance_memberships m ON (m.universe,m.epoch,m.player,m.alliance)=(v.universe,v.epoch,v.recruiter,v.alliance)
             WHERE (v.universe,v.epoch,v.recruiter,v.vigil,v.bell)=($1,$2,$3,$4,$5)
             AND b.kind='Planet' AND EXISTS(SELECT FROM s001_salvage s WHERE (s.universe,s.epoch)=($1,$2))")
            .bind(u.0).bind(e.0).bind(p.b.player.0).bind(p.vigil.0).bind(p.bell.0).bind(p.b.account.0)
            .fetch_one(&mut *tx).await?;
        let rules = crate::facts::rules(&mut tx, u).await?;
        crate::world_edit::fence_world_edits(&mut tx, u, at).await?;
        let i = OrderedInput {
            schema_version: 4,
            protocol: 4,
            id: InputId(p.key("install")),
            universe: u,
            epoch: e,
            actor: Actor::Scheduler,
            at,
            phase: 1,
            sequence: crate::ordering::next_sequence(&mut tx, u).await?,
            profile_hash: rules.hash.clone(),
            payload: Input::Command(Command::RecallFleet {
                fleet: FleetId::default(),
            }),
        };
        let state = Box::pin(crate::world::load_selected(
            &mut tx,
            u,
            e,
            &rules,
            &i.payload,
            None,
            crate::scoped_facts::Selection {
                owners: [p.b.player].into(),
                ..Default::default()
            },
        ))
        .await?;
        let relief = Relief {
            p,
            user: &user,
            rules: &rules,
            i: &i,
            state: &state,
            home: state.bodies[&p.vigil].coordinates,
            max: rules
                .artifact
                .universe
                .as_ref()
                .ok_or("missing universe")?
                .systems_per_galaxy
                .min(100),
        };
        let limit =
            fleet_slot_limit(state.research[&p.b.player].levels[&ResearchId::ComputerTechnology]);
        let away = relief.active().count() as i64;
        let mut receipt = json!({"slots":limit,"free_slots":limit-away});
        if !delayed {
            Box::pin(relief.depots(&mut tx, &mut receipt)).await?;
        }
        if stage_vigil {
            receipt["Vigil"] = Box::pin(relief.logistics(&mut tx, shifts)).await?;
        }
        sqlx::query(
            "UPDATE s001_warfare SET installed_at=coalesce(installed_at,$3),
            vigil_at=CASE WHEN $4 THEN $3 END, relief=relief || $5 WHERE (universe,epoch)=($1,$2)",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(at)
        .bind(stage_vigil)
        .bind(receipt)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

async fn inbound(tx: &mut Tx<'_>, p: Post) -> Result<bool> {
    Ok(sqlx::query_scalar("SELECT EXISTS(SELECT FROM mission_fleets WHERE universe=$1
       AND data->>'leg'='Outbound' AND data->'intent'->>'mission' IN ('Attack','Espionage','DestroyMoon')
       AND data->'intent'->'destination'->>'id'=$2)
       OR EXISTS(SELECT FROM missile_flights WHERE universe=$1 AND data->>'status'='InFlight'
       AND data->'terms'->'intent'->'target'->>'id'=$2)")
        .bind(p.b.universe.0).bind(p.vigil.to_string()).fetch_one(&mut **tx).await?)
}

struct Relief<'a> {
    p: Post,
    user: &'a str,
    i: &'a OrderedInput,
    state: &'a GameState,
    rules: &'a Ruleset,
    home: Coordinates,
    max: u32,
}

impl Relief<'_> {
    fn active(&self) -> impl Iterator<Item = &MissionFleet> {
        self.state
            .world
            .iter()
            .flat_map(|w| w.records.fleets.values())
            .filter(|f| f.owner == self.p.b.player && f.active())
    }

    fn stationed(&self, kind: ShipType, site: Option<BodyId>) -> i64 {
        self.state
            .inventories
            .iter()
            .filter(|s| {
                s.owner == self.p.b.player
                    && site.is_none_or(|id| id == s.body)
                    && s.item == ManufacturedItem::Ship(kind)
            })
            .map(|s| s.count)
            .sum()
    }

    fn reserve(&self, kind: ShipType) -> i64 {
        self.stationed(kind, None)
            + self
                .active()
                .flat_map(|f| &f.ships)
                .filter(|s| s.ship_type == kind)
                .map(|s| s.count)
                .sum::<i64>()
    }

    // Use the same capacity and fuel quote as launch. The launch debit
    // includes the return leg. Budget in whole units for the world edit.
    fn fuel(&self, flight: &FleetIntent, from: Coordinates, to: Coordinates) -> Result<i64> {
        Ok(fleet_terms(
            flight,
            from,
            to,
            &self.state.research[&self.p.b.player],
            self.rules,
        )?
        .fuel
            / SCALE)
    }

    fn far_edge(&self, from: Coordinates) -> Coordinates {
        Coordinates {
            galaxy: 1,
            system: if from.system > self.max / 2 {
                1
            } else {
                self.max
            },
            position: 1,
        }
    }

    async fn depots(&self, tx: &mut Tx<'_>, receipt: &mut Value) -> Result<()> {
        let (i, p) = (self.i, self.p);
        let recovered_bs = self.reserve(Battleship);
        // The first 28 at Vigil already cover the seven deployment escorts.
        let recovered_cr = self.reserve(Cruiser) - self.stationed(Cruiser, Some(p.vigil)).min(28);
        for (name, edge) in [("Ash Depot", self.max as i32), ("Ember Depot", 1)] {
            let coord:Option<Value>=sqlx::query_scalar("WITH anchor AS (SELECT b.system FROM s001_salvage_stations st JOIN bodies b ON b.id=st.body
                WHERE (st.universe,st.epoch)=($1,$2) AND b.galaxy=1 ORDER BY abs(b.system-$3),b.system LIMIT 1)
                SELECT jsonb_build_object('galaxy',1,'system',s,'position',pos)
                FROM generate_series(1,$4) s CROSS JOIN generate_series(4,12) pos
                WHERE NOT EXISTS(SELECT FROM bodies b WHERE b.universe=$1 AND (b.galaxy,b.system,b.position)=(1,s,pos))
                AND NOT EXISTS(SELECT FROM planet_abandonments a WHERE a.universe=$1 AND a.data->'released'='false'::jsonb
                AND a.data->'coordinates'=jsonb_build_object('galaxy',1,'system',s,'position',pos))
                AND NOT EXISTS(SELECT FROM mission_fleets f WHERE f.universe=$1 AND f.data->>'leg'='Outbound'
                AND f.data->'intent'->>'mission'='Colonize' AND f.data->'destination_coordinates'=jsonb_build_object('galaxy',1,'system',s,'position',pos))
                ORDER BY abs(s-coalesce((SELECT system FROM anchor),$3)),abs(pos-8),s,pos LIMIT 1")
                .bind(i.universe.0).bind(i.epoch.0).bind(edge).bind(self.max as i32).fetch_optional(&mut **tx).await?;
            let ash = name == "Ash Depot";
            let Some(c) = coord else {
                if ash {
                    return Err("no free slot for Ash Depot".into());
                }
                break;
            };
            let c: Coordinates = serde_json::from_value(c)?;
            let label = coordinate_label(c);
            let step = edit(
                tx,
                self.rules,
                i,
                name,
                json!({"op":"s001-station","user":self.user,"name":name,"planet":label}),
            )
            .await?;
            let body = BodyId(derived_id(step, "colony:0"));
            sqlx::query("INSERT INTO s001_warfare_depots VALUES($1,$2,$3)")
                .bind(i.universe.0)
                .bind(i.epoch.0)
                .bind(body.0)
                .execute(&mut **tx)
                .await?;
            // Account for existing combat inventory once, spending down the
            // large grant first so the smaller post remains worth visiting.
            let budget = |limit: i64, small: i64, held: i64| {
                if ash {
                    (limit - held).max(0)
                } else {
                    (limit + small - held).clamp(0, small)
                }
            };
            let ships = json!({"Battleship":budget(1200,24,recovered_bs),"Cruiser":budget(600,48,recovered_cr),
                "LargeCargo":if ash {12} else {4},"EspionageProbe":if ash {30} else {6}});
            let fuel = self.depot_fuel(body, c, ash)?;
            edit(
                tx,
                self.rules,
                i,
                &format!("reserve:{name}"),
                json!({"op":"give","user":self.user,"planet":label,
                "ships":ships,"resources":{"deuterium":fuel}}),
            )
            .await?;
            receipt[name] = json!({"coordinates":c,"ships":ships,"deuterium":fuel});
        }
        Ok(())
    }

    fn depot_fuel(&self, body: BodyId, coordinates: Coordinates, ash: bool) -> Result<i64> {
        let p = self.p;
        let quote = |mission, ships: &[(ShipType, i64)]| {
            let flight = p.flight(body, Target(p.vigil, p.b.player), mission, ships);
            self.fuel(&flight, coordinates, self.far_edge(coordinates))
        };
        // A week of ordinary sorties plus a full rotation of the four
        // heavy detachments and a single run to the Bell from Ash.
        let mut fuel = 7 * quote(
            Mission::Attack,
            &[(Battleship, 24), (Cruiser, 49), (LargeCargo, 4)],
        )? + 56 * quote(Mission::Espionage, &[(EspionageProbe, 3)])?;
        if ash {
            fuel += 4 * quote(Mission::Attack, &[(Battleship, 300), (Cruiser, 150)])?;
            let mut tanker = p.flight(
                body,
                Target(p.bell, p.b.player),
                Mission::Transport,
                &[(LargeCargo, 4)],
            );
            tanker.destination = MissionDestination::Body {
                id: p.bell,
                expected_kind: BodyKind::Moon,
                expected_owner: p.b.player,
            };
            tanker.cargo.deuterium = 90_000 * SCALE;
            fuel += 90_000 + self.fuel(&tanker, coordinates, self.home)?;
        }
        Ok(fuel)
    }

    async fn logistics(&self, tx: &mut Tx<'_>, shifts: i64) -> Result<Value> {
        let (p, i) = (self.p, self.i);
        let depots:Vec<(Uuid,Value)>=sqlx::query_as("SELECT b.id,jsonb_build_object('galaxy',b.galaxy,'system',b.system,'position',b.position)
            FROM s001_warfare_depots d JOIN bodies b ON (b.universe,b.id)=(d.universe,d.body)
            WHERE (d.universe,d.epoch,b.owner)=($1,$2,$3) ORDER BY b.system,b.position")
            .bind(i.universe.0).bind(i.epoch.0).bind(p.b.player.0).fetch_all(&mut **tx).await?;
        if depots.is_empty() {
            return Err("missing relief destination".into());
        }
        let loads = 5 + depots.len() as i64;
        let mut fuel = 0;
        for (index, (id, coord)) in depots.iter().enumerate() {
            let mut deployment = p.flight(
                p.vigil,
                Target(BodyId(*id), p.b.player),
                Mission::Deploy,
                &[(LargeCargo, 2), (Cruiser, 4)],
            );
            deployment.cargo =
                Resources::from_values([14_000 * SCALE, 8_000 * SCALE, 18_000 * SCALE]);
            let trips = 1 + (1..=5).filter(|day| day % depots.len() == index).count() as i64;
            fuel += trips
                * self.fuel(
                    &deployment,
                    self.home,
                    serde_json::from_value(coord.clone())?,
                )?;
        }
        let target = Target(BodyId(depots[0].0), p.b.player);
        let scouts = p.flight(p.vigil, target, Mission::Espionage, &[(EspionageProbe, 3)]);
        let tender = p.flight(
            p.vigil,
            target,
            Mission::Transport,
            &[(SmallCargo, 1), (LightFighter, 1)],
        );
        fuel += 56 * self.fuel(&scouts, self.home, self.far_edge(self.home))?
            + shifts * self.fuel(&tender, self.home, self.far_edge(self.home))?;
        let have =
            settle_production(self.state, &self.state.bodies[&p.vigil], i.at, self.rules)?.amounts;
        let need = Resources {
            metal: loads * 14_000 + shifts * 1000,
            crystal: loads * 8_000 + shifts * 800,
            deuterium: loads * 18_000 + shifts * 1200 + fuel,
        };
        let delta = Resources {
            metal: (need.metal - have.metal / SCALE).max(0),
            crystal: (need.crystal - have.crystal / SCALE).max(0),
            deuterium: (need.deuterium - have.deuterium / SCALE).max(0),
        };
        let mut before = std::collections::BTreeMap::new();
        let mut ships = std::collections::BTreeMap::new();
        // A Sunday tender already making the round trip still owns its hulls.
        let mut in_transit = std::collections::BTreeMap::<ShipType, i64>::new();
        for stack in self
            .active()
            .filter(|f| f.intent.origin == p.vigil && f.intent.mission == Mission::Transport)
            .flat_map(|f| &f.ships)
            .filter(|s| matches!(s.ship_type, LightFighter | SmallCargo))
        {
            *in_transit.entry(stack.ship_type).or_default() += stack.count;
        }
        for (kind, count) in [
            (Battleship, 0),
            (LargeCargo, loads * 2),
            (Cruiser, loads * 4),
            (EspionageProbe, 30),
            (SmallCargo, 1),
            (LightFighter, 1),
        ] {
            let n = self.stationed(kind, Some(p.vigil));
            before.insert(kind, n);
            let missing = count - n - in_transit.get(&kind).copied().unwrap_or_default();
            if missing > 0 {
                ships.insert(kind, missing);
            }
        }
        if !ships.is_empty() || delta != Resources::default() {
            edit(
                tx,
                self.rules,
                i,
                "logistics",
                json!({"op":"give","user":self.user,"planet":coordinate_label(self.home),
                "ships":ships,"resources":delta}),
            )
            .await?;
        }
        Ok(
            json!({"coordinates":self.home,"stationed_before":before,"tender_away":in_transit,"resources_before_micro":have,
            "ships_added":ships,"resources_added":delta,"loads":loads,"flight_fuel":fuel,"tender_shifts":shifts}),
        )
    }
}
