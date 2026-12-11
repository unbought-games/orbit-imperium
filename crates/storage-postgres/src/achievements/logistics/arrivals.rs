use super::*;

pub(super) struct Movement<'a> {
    pub report: ReportId,
    pub fleet: FleetId,
    pub owner: PlayerId,
    pub from: BodyId,
    pub from_kind: Option<BodyKind>,
    pub from_coords: Option<Coordinates>,
    pub target: BodyId,
    pub target_kind: BodyKind,
    pub target_coords: Coordinates,
    pub recipient: PlayerId,
    pub cargo: Resources,
    pub ships: &'a [ShipStack],
    pub transport: bool,
    pub redirected: bool,
    pub speed_percent: Option<u32>,
}

impl<'a> Movement<'a> {
    pub(super) fn from_fleet(
        s: &GameState,
        report: &MissionReport,
        f: &'a MissionFleet,
    ) -> Option<Self> {
        let MissionDestination::Body {
            id: target,
            expected_kind: target_kind,
            expected_owner: recipient,
        } = f.intent.destination
        else {
            return None;
        };
        let transport = match (&f.intent.mission, report.kind.as_str()) {
            (Mission::Transport, "Delivered") => true,
            (Mission::Deploy, "Deployed") => false,
            _ => return None,
        };
        // Runtime redirect changes the operational destination only for the
        // destroyed moon's bound parent. The sealed launch terms retain its ID.
        let redirected = transport
            && target_kind == BodyKind::Planet
            && matches!(
            f.terms.intent.destination,
            MissionDestination::Body{id,expected_owner,expected_kind:BodyKind::Moon}
                if id!=target && expected_owner==recipient);
        let original = f.terms.intent.origin;
        let from_kind = if original != f.intent.origin {
            Some(BodyKind::Moon)
        } else {
            s.bodies.get(&original).map(|b| b.kind)
        };
        Some(Self {
            report: report.id,
            fleet: f.id,
            owner: f.owner,
            from: original,
            from_kind,
            from_coords: Some(f.origin_coordinates),
            target,
            target_kind,
            target_coords: f.destination_coordinates,
            recipient,
            cargo: f.cargo,
            ships: &f.ships,
            transport,
            redirected,
            speed_percent: Some(f.intent.speed_percent),
        })
    }

    pub(super) async fn apply(
        &self,
        tx: &mut Tx<'_>,
        i: &OrderedInput,
        grants: &mut Vec<Grant>,
    ) -> Result<(), StoreError> {
        let military = self
            .ships
            .iter()
            .any(|s| s.count > 0 && is_military(s.ship_type));
        if !self.transport
            && self.owner == self.recipient
            && self.target_kind == BodyKind::Planet
            && military
        {
            observe(
                tx,
                i,
                "military-deploy",
                self.owner,
                self.target.0,
                json!({"fleet":self.fleet,"report":self.report}),
            )
            .await?;
        }

        let amounts = self.cargo.values();
        let total: i128 = amounts.iter().copied().map(i128::from).sum();
        if total <= 0 || amounts.iter().any(|&n| n < 0) {
            return Ok(());
        }
        let own = self.owner == self.recipient;
        let alliance = if own {
            None
        } else {
            sqlx::query_scalar::<_, Uuid>(
                "SELECT a.alliance FROM alliance_affiliation_history a
                JOIN alliance_affiliation_history b USING(universe,epoch,alliance)
                WHERE a.universe=$1 AND a.epoch=$2 AND a.player=$3 AND b.player=$4
                AND a.valid_from<=$5 AND (a.valid_until IS NULL OR $5<a.valid_until)
                AND b.valid_from<=$5 AND (b.valid_until IS NULL OR $5<b.valid_until)
                ORDER BY a.valid_from DESC,b.valid_from DESC LIMIT 1",
            )
            .bind(i.universe.0)
            .bind(i.epoch.0)
            .bind(self.owner.0)
            .bind(self.recipient.0)
            .bind(i.at)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?
        };
        let home = self.redirected
            && !own
            && crate::bootstrap::viewer_homeworld(tx, i.universe, self.owner)
                .await?
                .is_some_and(|(id, _)| id == self.from);
        let facts = json!({"recipient":self.recipient,"origin":self.from,"origin_kind":self.from_kind,
            "target":self.target,"target_kind":self.target_kind,"system":[self.target_coords.galaxy,self.target_coords.system],
            "report":self.report,"alliance":alliance,"transport":self.transport,"redirected":self.redirected,"homeworld":home});
        observe(tx, i, "cargo-arrival", self.owner, self.fleet.0, facts).await?;
        let evidence = json!({"fleet":self.fleet,"report":self.report});
        let mut award = |id| grants.push(Grant::new(self.owner, id, evidence.clone()));
        if !own {
            for id in delivery_tiers(self.cargo) {
                award(id);
            }
            if alliance.is_some() {
                award("at-your-service");
            }
            if self.redirected {
                award("rerouted");
            }
        } else {
            if [
                ShipType::SmallCargo,
                ShipType::LargeCargo,
                ShipType::LightFighter,
                ShipType::HeavyFighter,
            ]
            .into_iter()
            .all(|kind| {
                self.ships
                    .iter()
                    .any(|s| s.ship_type == kind && s.count > 0)
            }) {
                award("escorts-provided");
            }
            if self.from != self.target
                && self.from_kind == Some(BodyKind::Planet)
                && self.target_kind == BodyKind::Planet
            {
                award("relocation-allowance");
            }
            if self.from_coords == Some(self.target_coords)
                && self.from_kind.is_some_and(|k| k != self.target_kind)
            {
                award("upstairs-downstairs");
            }
            if !self.transport && military && self.speed_percent.is_some_and(|n| n <= 30) {
                award("see-you-in-the-morning");
            }
        }
        let rows: Vec<(Uuid, String, Value)> = sqlx::query_as(include_str!("delivery_rules.sql"))
            .bind(i.universe.0)
            .bind(i.epoch.0)
            .bind(self.owner.0)
            .bind(self.fleet.0)
            .bind(i.id.0)
            .fetch_all(&mut **tx)
            .await
            .map_err(db_error)?;
        for (player, id, links) in rows {
            grants.push(Grant::new(
                PlayerId(player),
                id,
                json!({"fleet":self.fleet,"report":self.report,"links":links}),
            ));
        }
        Ok(())
    }
}

fn delivery_tiers(resources: Resources) -> Vec<&'static str> {
    let amounts = resources.values();
    let total: i128 = amounts.into_iter().map(i128::from).sum();
    if total <= 0 || amounts.iter().any(|&n| n < 0) {
        return vec![];
    }
    let mut ids = vec!["first-delivery"];
    if amounts.iter().all(|&n| n > 0) {
        ids.push("mixed-freight");
    }
    if total == i128::from(SCALE) {
        ids.push("one-item-no-bag");
    }
    if total >= i128::from(100_000 * SCALE) {
        ids.push("freight-elevator");
    }
    if total >= i128::from(1_000_000 * SCALE) {
        ids.push("bulk-rate");
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delivery_tiers_use_received_resource_units_and_all_qualifying_thresholds() {
        assert!(delivery_tiers(Resources::default()).is_empty());
        assert_eq!(
            delivery_tiers(Resources::from_values([0, SCALE, 0])),
            ["first-delivery", "one-item-no-bag"]
        );
        assert_eq!(
            delivery_tiers(Resources::from_values([
                990_000 * SCALE,
                9_999 * SCALE,
                SCALE
            ])),
            [
                "first-delivery",
                "mixed-freight",
                "freight-elevator",
                "bulk-rate"
            ]
        );
        assert_eq!(
            delivery_tiers(Resources::from_values([0, 0, 99_999 * SCALE])),
            ["first-delivery"]
        );
    }
}
