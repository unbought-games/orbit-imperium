use crate::*;
use orbit_application::*;
use orbit_engine::*;
use sqlx::{Row, postgres::PgRow};
use std::collections::BTreeMap;
fn decode<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Result<T, StoreError> {
    serde_json::from_value(value).map_err(|_| StoreError::CorruptData)
}
fn enum_text<T: serde::de::DeserializeOwned>(s: String) -> Result<T, StoreError> {
    decode(serde_json::Value::String(s))
}
pub(crate) async fn bodies(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    rows: Vec<PgRow>,
) -> Result<Vec<Body>, StoreError> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let ids = rows
        .iter()
        .map(|r| r.try_get::<uuid::Uuid, _>("id"))
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    let mut buildings: BTreeMap<uuid::Uuid, BTreeMap<Building, u32>> = BTreeMap::new();
    for row in sqlx::query("SELECT body,building,level FROM building_levels WHERE body=ANY($1)")
        .bind(&ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
    {
        buildings
            .entry(row.try_get("body").map_err(db_error)?)
            .or_default()
            .insert(
                enum_text(row.try_get("building").map_err(db_error)?)?,
                u32::try_from(row.try_get::<i64, _>("level").map_err(db_error)?)
                    .map_err(|_| StoreError::CorruptData)?,
            );
    }
    let mut capacities: BTreeMap<_, _> = sqlx::query_as::<_, (uuid::Uuid, serde_json::Value)>(
        "SELECT body,capacity FROM legacy_body_capacities WHERE body=ANY($1)",
    )
    .bind(&ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?
    .into_iter()
    .collect();
    let mut out = Vec::with_capacity(rows.len());
    for (r, id) in rows.into_iter().zip(ids) {
        let levels = buildings.remove(&id).ok_or(StoreError::CorruptData)?;
        if Building::ALL.iter().any(|b| !levels.contains_key(b)) {
            return Err(StoreError::CorruptData);
        }
        out.push(Body {
            name: r.try_get("name").map_err(db_error)?,
            id: id.into(),
            universe: UniverseId(r.try_get("universe").map_err(db_error)?),
            owner: PlayerId(r.try_get("owner").map_err(db_error)?),
            kind: enum_text(r.try_get("kind").map_err(db_error)?)?,
            coordinates: coordinates(&r)?,
            fields: u32::try_from(r.try_get::<i64, _>("fields").map_err(db_error)?)
                .map_err(|_| StoreError::CorruptData)?,
            max_temperature: r.try_get("max_temperature").map_err(db_error)?,
            retained_capacity: capacities.remove(&id).map(decode).transpose()?,
            checkpoint: ResourceCheckpoint {
                amounts: decode(r.try_get("amounts").map_err(db_error)?)?,
                carry: decode(r.try_get("carry").map_err(db_error)?)?,
                at: r.try_get("checkpoint_at").map_err(db_error)?,
            },
            levels,
            revision: r.try_get("revision").map_err(db_error)?,
        });
    }
    Ok(out)
}
fn coordinates(r: &PgRow) -> Result<Coordinates, StoreError> {
    let read = |key| {
        u32::try_from(r.try_get::<i32, _>(key).map_err(db_error)?)
            .map_err(|_| StoreError::CorruptData)
    };
    Ok(Coordinates {
        galaxy: read("galaxy")?,
        system: read("system")?,
        position: read("position")?,
    })
}
pub(crate) async fn public_destinations(
    tx: &mut crate::ordering::Tx<'_>,
    universe: UniverseId,
) -> Result<Vec<PublicDestination>, StoreError> {
    let destinations = sqlx::query("SELECT id,galaxy,system,position,kind,name FROM bodies WHERE universe=$1 ORDER BY galaxy,system,position,kind,id LIMIT 101").bind(universe.0).fetch_all(&mut **tx).await.map_err(db_error)?.into_iter().map(|r|Ok(PublicDestination{name:r.try_get("name").map_err(db_error)?,id:BodyId(r.try_get("id").map_err(db_error)?),coordinates:coordinates(&r)?,kind:enum_text(r.try_get("kind").map_err(db_error)?)?})).collect::<Result<Vec<_>,StoreError>>()?;
    Ok(destinations)
}
impl GameStore for PgStore {
    async fn bootstrap_player_policy(
        &self,
        p: Principal,
    ) -> Result<player_permissions::PlayerAccessPolicy, StoreError> {
        let policy: sqlx::types::Json<player_permissions::PlayerAccessPolicy> = sqlx::query_scalar(
            "SELECT COALESCE(up.player_access,'{}'::jsonb) FROM universe_memberships m
             LEFT JOIN universe_policies_v2 up ON up.universe=m.universe
             WHERE m.account=$1 AND m.universe=$2 AND m.player=$3",
        )
        .bind(p.account.0)
        .bind(p.universe.0)
        .bind(p.player.0)
        .fetch_optional(self.read_pool()?)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
        Ok(policy.0)
    }
    fn newspaper_enabled(&self) -> bool {
        self.newspaper_enabled
    }

    async fn public_observation(
        &self,
        universe: UniverseId,
        feed: PublicFeed,
    ) -> Result<PublicObservation, StoreError> {
        self.read_public_observation(universe, feed).await
    }

    async fn shared_report_universe(
        &self,
        token: uuid::Uuid,
    ) -> Result<Option<UniverseId>, StoreError> {
        sqlx::query_scalar::<_,uuid::Uuid>("SELECT r.universe FROM mission_report_shares s JOIN mission_reports r ON r.id=s.report WHERE s.token=$1").bind(token).fetch_optional(self.read_pool()?).await.map(|u|u.map(UniverseId)).map_err(db_error)
    }

    async fn bound_machine_admit4(&self, e: CommandEnvelopeV4) -> Result<BoundReceipt, StoreError> {
        self.admit_machine(e).await
    }

    async fn update_stream_recheck(&self, b: Binding) -> Result<std::time::Duration, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        crate::binding::check_read(&mut tx, b).await?;
        crate::bots::observation_recheck(&mut tx, b).await
    }
    async fn bot_observe(&self, b: Binding) -> Result<(), StoreError> {
        let mut tx = self.begin_tx(self.read_pool()?).await?;
        crate::binding::check_read(&mut tx, b).await?;
        crate::bots::observe(&mut tx, b).await
    }
    async fn bot_world_query(
        &self,
        q: WorldQuery,
    ) -> Result<Option<ReadSnapshot<BoundWorld<serde_json::Value>>>, StoreError> {
        self.machine_world_query(q).await
    }
    async fn report_share_request(
        &self,
        report: ReportId,
        q: ReportShareRequest,
    ) -> Result<ReportShareStatus, StoreError> {
        self.manage_report_share_request(report, q).await
    }

    async fn press_public(
        &self,
        u: UniverseId,
        q: PublicPressQuery,
    ) -> Result<PublicPressView, StoreError> {
        let mut view = self.read_public_press(u, q).await?;
        self.add_press_illustration(u, &mut view).await?;
        Ok(view)
    }
    async fn press_art_object_key(
        &self,
        u: UniverseId,
        clipping: uuid::Uuid,
    ) -> Result<String, StoreError> {
        self.press_art_object(u, clipping).await
    }
    async fn press_query(&self, q: PressQueryRequest) -> Result<PressView, StoreError> {
        self.read_press(q).await
    }
    async fn press_command(&self, q: PressCommandRequest) -> Result<PressReceipt, StoreError> {
        self.commit_press(q).await
    }
    async fn opening_mail(
        &self,
        u: UniverseId,
        digest: &str,
        op: OpeningMail,
    ) -> Result<serde_json::Value, StoreError> {
        self.character_mail(u.0, digest, op).await
    }
    async fn opening_salvage(
        &self,
        b: Binding,
        a: SalvageAction,
    ) -> Result<serde_json::Value, StoreError> {
        self.salvage_action(b, a).await
    }
    async fn opening_status(
        &self,
        binding: Binding,
        discover: bool,
    ) -> Result<OpeningStatus, StoreError> {
        self.visit_opening(binding, discover).await
    }
    async fn chat_query(&self, q: ChatQueryRequest) -> Result<ChatView, StoreError> {
        self.read_chat(q).await
    }
    async fn chat_command(&self, q: ChatCommandRequest) -> Result<ChatCommandResult, StoreError> {
        self.commit_chat(q).await
    }
    async fn social_query(&self, q: SocialQueryRequest) -> Result<SocialView, StoreError> {
        self.read_social(q).await
    }
    async fn social_command(
        &self,
        q: SocialCommandRequest,
    ) -> Result<SocialCommandResult, StoreError> {
        self.commit_social(q).await
    }
    async fn alliance_media(
        &self,
        b: Binding,
        alliance: uuid::Uuid,
        action: MediaOperation,
    ) -> Result<AllianceMediaLibrary, StoreError> {
        self.manage_alliance_media(b, alliance, action).await
    }
    async fn alliance_media_read(
        &self,
        universe: UniverseId,
        id: uuid::Uuid,
        account: Option<AccountId>,
    ) -> Result<AllianceMedia, StoreError> {
        self.read_alliance_media(universe, id, account).await
    }
    async fn alliance_query(&self, q: AllianceQueryRequest) -> Result<AllianceView, StoreError> {
        self.read_alliances(q).await
    }
    async fn alliance_command(
        &self,
        q: AllianceCommandRequest,
    ) -> Result<AllianceCommandResult, StoreError> {
        self.commit_alliance(q).await
    }
    async fn recruitment_directory(
        &self,
        universe: UniverseId,
        query: RecruitmentSearch,
    ) -> Result<RecruitmentDirectory, StoreError> {
        self.read_recruitment_directory(universe, query).await
    }
    async fn alliance_invitation(
        &self,
        universe: UniverseId,
        token: uuid::Uuid,
    ) -> Result<PublicAlliance, StoreError> {
        self.read_alliance_invitation(universe, token).await
    }
    async fn public_alliance(
        &self,
        universe: UniverseId,
        alliance: uuid::Uuid,
    ) -> Result<PublicAlliance, StoreError> {
        self.read_public_alliance(universe, alliance).await
    }

    async fn location_appearance(
        &self,
        slug: &str,
        at: Coordinates,
        kind: BodyKind,
    ) -> Result<Option<LocationAppearance>, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        let universe = sqlx::query("SELECT u.id,u.name,r.profile FROM universes u JOIN rulesets r ON r.hash=u.profile_hash WHERE universe_name_key(u.name)=$1")
            .bind(slug).fetch_optional(&mut *tx).await.map_err(db_error)?;
        let Some(universe) = universe else {
            return Ok(None);
        };
        let rules = crate::facts::decode_rules(universe.try_get("profile").map_err(db_error)?)?;
        if !rules
            .artifact
            .universe
            .as_ref()
            .is_some_and(|u| u.contains(at))
        {
            return Ok(None);
        }
        let id = UniverseId(universe.try_get("id").map_err(db_error)?);
        let row = sqlx::query("SELECT id,owner,name FROM bodies WHERE universe=$1 AND galaxy=$2 AND system=$3 AND position=$4 AND kind=$5")
            .bind(id.0).bind(at.galaxy as i32).bind(at.system as i32).bind(at.position as i32)
            .bind(match kind { BodyKind::Planet => "Planet", BodyKind::Moon => "Moon" })
            .fetch_optional(&mut *tx).await.map_err(db_error)?;
        let body = row
            .map(|r| -> Result<LocationBody, StoreError> {
                Ok(LocationBody {
                    id: BodyId(r.try_get("id").map_err(db_error)?),
                    owner: PlayerId(r.try_get("owner").map_err(db_error)?),
                    kind,
                    name: r.try_get("name").map_err(db_error)?,
                })
            })
            .transpose()?;
        tx.commit().await.map_err(db_error)?;
        Ok(Some(LocationAppearance {
            universe: id,
            universe_name: universe.try_get("name").map_err(db_error)?,
            coordinates: at,
            body,
        }))
    }

    async fn ranking_facts(&self, binding: Binding) -> Result<RankingFacts, StoreError> {
        self.read_rankings(binding).await
    }

    async fn public_fleet_destinations(
        &self,
        binding: Binding,
        bodies: Vec<BodyId>,
    ) -> Result<Vec<PublicDestination>, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        crate::binding::check_read(&mut tx, binding).await?;
        let ids: Vec<_> = bodies.into_iter().map(|body| body.0).collect();
        let rows = sqlx::query("SELECT id,galaxy,system,position,kind,name FROM bodies WHERE universe=$1 AND id=ANY($2) ORDER BY id")
            .bind(binding.universe.0).bind(ids).fetch_all(&mut *tx).await.map_err(db_error)?;
        let destinations = rows
            .into_iter()
            .map(|row| {
                Ok(PublicDestination {
                    id: BodyId(row.try_get("id").map_err(db_error)?),
                    coordinates: coordinates(&row)?,
                    kind: enum_text(row.try_get("kind").map_err(db_error)?)?,
                    name: row.try_get("name").map_err(db_error)?,
                })
            })
            .collect::<Result<_, StoreError>>()?;
        tx.commit().await.map_err(db_error)?;
        Ok(destinations)
    }

    async fn player_alliances(
        &self,
        binding: Binding,
        players: Vec<PlayerId>,
    ) -> Result<PublicPlayerAlliances, StoreError> {
        self.read_player_alliances(binding, players).await
    }

    async fn arrival_presentation(
        &self,
        binding: Binding,
        bodies: Vec<BodyId>,
    ) -> Result<ArrivalPresentation, StoreError> {
        self.read_arrival_presentation(binding, bodies).await
    }
    async fn body_appearances(
        &self,
        binding: Binding,
        bodies: Vec<BodyId>,
    ) -> Result<BodyAppearances, StoreError> {
        self.read_body_appearances(binding, bodies).await
    }
    async fn set_body_appearance(
        &self,
        binding: Binding,
        body: BodyId,
        slot: u8,
    ) -> Result<(), StoreError> {
        self.write_body_appearance(binding, body, slot).await
    }
    async fn set_arrival_recruitment(
        &self,
        b: Binding,
        intent: Option<RecruitmentIntent>,
    ) -> Result<(), StoreError> {
        self.write_arrival_recruitment(b, intent).await
    }
    async fn complete_arrival(&self, binding: Binding) -> Result<(), StoreError> {
        self.write_arrival_completion(binding).await
    }

    async fn public_player_names(
        &self,
        binding: Binding,
        players: Vec<PlayerId>,
    ) -> Result<PublicPlayerNames, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        crate::binding::check_read(&mut tx, binding).await?;
        let ids: Vec<_> = players.into_iter().map(|p| p.0).collect();
        // Never read OIDC payloads or credentials. Membership scopes the lookup
        // to this universe; all visible IDs are resolved in one batch.
        let rows: Vec<(uuid::Uuid, String)> = sqlx::query_as(
            "SELECT m.player,a.name FROM universe_memberships m JOIN accounts a ON a.id=m.account WHERE m.universe=$1 AND m.player=ANY($2)",
        ).bind(binding.universe.0).bind(ids).fetch_all(&mut *tx).await.map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(rows
            .into_iter()
            .filter(|(_, name)| !name.trim().is_empty())
            .map(|(id, name)| (PlayerId(id), name))
            .collect())
    }

    async fn bound_world_query(
        &self,
        b: Binding,
        query: WorldQueryKind,
    ) -> Result<ReadSnapshot<(QuoteSnapshot, i64)>, StoreError> {
        Ok(self
            .load_scoped_snapshot(FactQuery::World { binding: b, query })
            .await?
            .into_quote())
    }
    async fn bound_presence4(&self, e: CommandEnvelopeV4) -> Result<BoundReceipt, StoreError> {
        let command = e.domain().map_err(|_| StoreError::Conflict)?;
        if !matches!(
            command,
            Command::World {
                action: WorldAction::RecordForegroundPresence {
                    paired_command_id: None,
                    ..
                }
            }
        ) {
            return Err(StoreError::Conflict);
        }
        let receipt = self
            .admit_checked(
                Actor::Player(e.binding.player),
                e.binding.universe,
                CommandEnvelope {
                    protocol: 4,
                    epoch: e.binding.epoch,
                    command_id: e.command_id,
                    command,
                },
                Some((e.binding, hash(&e))),
            )
            .await?;
        let mut receipt = BoundReceipt::new(e.binding, receipt);
        receipt.protocol = 4;
        Ok(receipt)
    }

    async fn bound_admit4(&self, pair: ForegroundAction) -> Result<BoundReceipt, StoreError> {
        self.admit_pair(pair).await
    }
    async fn bound_world(
        &self,
        b: Binding,
    ) -> Result<ReadSnapshot<(QuoteSnapshot, i64)>, StoreError> {
        Ok(self
            .load_scoped_snapshot(FactQuery::Overview(b))
            .await?
            .into_quote())
    }
    async fn mark_inbox_read(&self, q: InboxReadRequest) -> Result<ReportsReadResult, StoreError> {
        let selection = crate::inbox_reads::Selection::from_targets(&q.targets)?;
        let reports = ReportsReadRequest {
            context: q.context,
            reports: selection.reports.iter().copied().collect(),
        };
        self.read_inbox_selection(reports, Some(selection)).await
    }
    async fn mark_reports_read(
        &self,
        q: ReportsReadRequest,
    ) -> Result<ReportsReadResult, StoreError> {
        if !q.valid_size() {
            return Err(StoreError::Conflict);
        }
        self.read_inbox_selection(q, None).await
    }
    async fn world_reports(
        &self,
        q: ReportsQuery4,
    ) -> Result<ReadSnapshot<(ReportsPage4, i64)>, StoreError> {
        self.report_page(q).await
    }
    async fn report_share(
        &self,
        binding: Binding,
        report: ReportId,
        action: ReportShareAction,
    ) -> Result<ReportShareStatus, StoreError> {
        self.manage_report_share(binding, report, action).await
    }
    async fn shared_report(&self, token: uuid::Uuid) -> Result<SharedReport, StoreError> {
        self.read_shared_report(token).await
    }
    async fn world_report(
        &self,
        b: Binding,
        id: ReportId,
    ) -> Result<ReadSnapshot<(ReportDetail4, i64, i64)>, StoreError> {
        self.report_detail(b, id).await
    }

    async fn bound_admit3(&self, e: CommandEnvelopeV3) -> Result<BoundReceipt, StoreError> {
        let domain = e.domain().map_err(|_| StoreError::Conflict)?;
        let intent = e.intent_hash().map_err(|_| StoreError::Conflict)?;
        let receipt = self
            .admit_checked(
                Actor::Player(e.binding.player),
                e.binding.universe,
                domain,
                Some((e.binding, intent)),
            )
            .await?;
        let mut r = BoundReceipt::new(e.binding, receipt);
        r.protocol = 3;
        Ok(r)
    }
    async fn current_binding(
        &self,
        a: AccountId,
        u: UniverseId,
    ) -> Result<(Binding, i64), StoreError> {
        self.discover(a, u).await
    }
    async fn bound_view(&self, b: Binding) -> Result<ReadSnapshot<ViewerSnapshot>, StoreError> {
        self.view_checked(Actor::Player(b.player), b.universe, Some(b))
            .await
    }
    async fn bound_quote(
        &self,
        b: Binding,
        r: &QuoteRequest,
    ) -> Result<ReadSnapshot<(QuoteSnapshot, i64)>, StoreError> {
        Ok(self
            .load_scoped_snapshot(FactQuery::Quote {
                binding: b,
                request: r.clone(),
            })
            .await?
            .into_quote())
    }
    async fn bound_admit(&self, e: CommandEnvelopeV2) -> Result<BoundReceipt, StoreError> {
        let domain = e.domain().map_err(|_| StoreError::Conflict)?;
        let intent = e.intent_hash().map_err(|_| StoreError::Conflict)?;
        let receipt = self
            .admit_checked(
                Actor::Player(e.binding.player),
                e.binding.universe,
                domain,
                Some((e.binding, intent)),
            )
            .await?;
        Ok(BoundReceipt::new(e.binding, receipt))
    }
    async fn bound_receipt(&self, b: Binding, id: CommandId) -> Result<BoundReceipt, StoreError> {
        self.receipt_v2(b, id).await
    }

    async fn admit(
        &self,
        actor: Actor,
        u: UniverseId,
        envelope: CommandEnvelope,
    ) -> Result<Receipt, StoreError> {
        self.admit_input(actor, u, envelope).await
    }
    async fn receipt(
        &self,
        actor: Actor,
        u: UniverseId,
        id: CommandId,
    ) -> Result<Receipt, StoreError> {
        self.read_receipt(actor, u, id).await
    }
    async fn claim_next(
        &self,
        u: UniverseId,
        worker: WorkerId,
    ) -> Result<Option<Claim>, StoreError> {
        self.claim_head(u, worker).await
    }
    async fn load_claim(&self, claim: &Claim) -> Result<ClaimSnapshot, StoreError> {
        let _facts =
            crate::worker_observation::Timer::start(crate::worker_observation::Phase::FactLoad);
        self.claim_facts(claim).await
    }
    async fn renew_claim(&self, claim: &Claim) -> Result<Claim, StoreError> {
        self.renew(claim).await
    }
    async fn commit_claim(
        &self,
        claim: &Claim,
        result: TransitionResult,
    ) -> Result<CommitOutcome, StoreError> {
        self.commit(claim, result).await
    }
    async fn fail_claim(&self, claim: &Claim, error: &InvariantError) -> Result<(), StoreError> {
        self.block(claim, error).await
    }
    async fn load_quote(
        &self,
        actor: Actor,
        u: UniverseId,
        request: &QuoteRequest,
    ) -> Result<QuoteSnapshot, StoreError> {
        self.quote_facts(actor, u, request).await
    }
    async fn member_protocol(&self, account: AccountId, u: UniverseId) -> Result<i32, StoreError> {
        let mut connection = self.acquire_pool(self.read_pool()?).await?;
        let row = sqlx::query(
            "SELECT r.profile::text AS profile,u.profile_hash,u.speed
             FROM universe_memberships m JOIN universes u ON u.id=m.universe
             LEFT JOIN rulesets r ON r.hash=u.profile_hash WHERE m.account=$1 AND m.universe=$2",
        )
        .bind(account.0)
        .bind(u.0)
        .fetch_optional(&mut *connection)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
        Ok(crate::facts::rules_from_row(&row)?.protocol())
    }
    async fn load_rules(&self, u: UniverseId) -> Result<Ruleset, StoreError> {
        self.world_rules(u).await
    }

    async fn ready(&self) -> Result<(), StoreError> {
        self.check_startup(None)
            .await
            .map_err(crate::StartupError::store_error)
    }
    async fn load_view(
        &self,
        actor: Actor,
        universe: UniverseId,
    ) -> Result<ViewerSnapshot, StoreError> {
        self.view_checked(actor, universe, None)
            .await
            .map(|s| s.facts)
    }
}
impl PgStore {
    pub(crate) async fn view_checked(
        &self,
        actor: Actor,
        universe: UniverseId,
        binding: Option<Binding>,
    ) -> Result<ReadSnapshot<ViewerSnapshot>, StoreError> {
        let Actor::Player(player) = actor else {
            return Err(StoreError::NotFound);
        };
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        let u = sqlx::query("SELECT epoch,speed FROM universes WHERE id=$1")
            .bind(universe.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::NotFound)?;
        if let Some(binding) = binding {
            crate::binding::check_read(&mut tx, binding).await?;
        }
        let revision: i64 =
            sqlx::query_scalar("SELECT revision FROM viewer_heads WHERE universe=$1 AND player=$2")
                .bind(universe.0)
                .bind(player.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_error)?
                .ok_or(StoreError::NotFound)?;
        let at = crate::snapshots::safe_time(&mut tx, universe, player).await?;
        let rules = crate::facts::rules(&mut tx, universe).await?;
        if rules.world() {
            let snapshot = crate::world::viewer_snapshot(
                &mut tx,
                universe,
                Epoch(u.try_get("epoch").map_err(db_error)?),
                player,
                revision,
                at,
                rules,
            )
            .await?;
            let snapshot = crate::snapshots::wrap(&mut tx, universe, player, snapshot).await?;
            tx.commit().await.map_err(db_error)?;
            return Ok(snapshot);
        }
        let rows = sqlx::query("SELECT * FROM bodies WHERE universe=$1 AND owner=$2 ORDER BY id")
            .bind(universe.0)
            .bind(player.0)
            .fetch_all(&mut *tx)
            .await
            .map_err(db_error)?;
        let owned = bodies(&mut tx, rows).await?;
        let inventories = crate::progression::inventory(
            &mut tx,
            &owned.iter().map(|b| b.id.0).collect::<Vec<_>>(),
        )
        .await?;
        let research = crate::progression::research(&mut tx, &[player.0])
            .await?
            .remove(&player)
            .ok_or(StoreError::CorruptData)?;
        let destinations = public_destinations(&mut tx, universe).await?;

        let constructions=sqlx::query("SELECT * FROM constructions WHERE universe=$1 AND owner=$2 AND status='Active' ORDER BY id").bind(universe.0).bind(player.0).fetch_all(&mut *tx).await.map_err(db_error)?.into_iter().map(crate::entities::construction).collect::<Result<_,_>>()?;
        let fleet_rows=sqlx::query("SELECT * FROM fleets WHERE universe=$1 AND owner=$2 AND status<>'Completed' ORDER BY id").bind(universe.0).bind(player.0).fetch_all(&mut *tx).await.map_err(db_error)?;
        let fleets = crate::entities::fleets(&mut tx, fleet_rows).await?;
        let mut reports = Vec::new();
        for row in sqlx::query("SELECT r.* FROM reports r JOIN report_recipients rr ON rr.report=r.id WHERE r.universe=$1 AND rr.player=$2 ORDER BY r.at_ms DESC,r.id DESC LIMIT 101").bind(universe.0).bind(player.0).fetch_all(&mut *tx).await.map_err(db_error)?{reports.push(crate::entities::report(&mut tx,row).await?);}
        let mut keys = vec![
            ("research".to_owned(), player.0),
            ("fleets".to_owned(), player.0),
        ];
        for b in &owned {
            keys.push(("constructions".to_owned(), b.id.0));
            keys.push((format!("inventory:{player}"), b.id.0));
        }
        for (kind, key) in keys {
            let revision: Option<i64> = sqlx::query_scalar(
                "SELECT revision FROM collection_heads WHERE universe=$1 AND kind=$2 AND key=$3",
            )
            .bind(universe.0)
            .bind(kind)
            .bind(key)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?;
            if !revision.is_some_and(|r| r >= 0) {
                return Err(StoreError::CorruptData);
            }
        }
        let coverage = FactCoverage {
            production_bodies: Default::default(),
            research_operation_ids: Default::default(),
            research_slot_players: Default::default(),
            owned_body_players: Default::default(),
            lab_construction_players: Default::default(),
            manufacturing_operation_ids: Default::default(),
            manufacturing_bodies: Default::default(),
            reservation_bodies: Default::default(),
            bodies: owned.iter().map(|b| b.id).collect(),
            construction_bodies: owned.iter().map(|b| b.id).collect(),
            inventory_owners: owned.iter().map(|b| (b.id, b.owner)).collect(),
            research_players: std::collections::BTreeSet::from([player]),
            fleet_owners: std::collections::BTreeSet::from([player]),
            ..Default::default()
        };
        let progression = if rules.progression() {
            Some(
                crate::progression_state::load(
                    &mut tx,
                    universe,
                    Epoch(u.try_get("epoch").map_err(db_error)?),
                    &rules,
                    actor,
                    &Input::Command(Command::RecallFleet {
                        fleet: FleetId::default(),
                    }),
                    None,
                )
                .await?,
            )
        } else {
            None
        };
        let world = None;
        let coverage = progression
            .as_ref()
            .map_or(coverage, |s| s.coverage.clone());
        let snapshot = ViewerSnapshot {
            homeworld: crate::bootstrap::viewer_homeworld(&mut tx, universe, player).await?,
            unread_report: None,
            world,
            progression,
            coverage,
            universe,
            epoch: Epoch(u.try_get("epoch").map_err(db_error)?),
            player,
            revision,
            at,
            rules,
            constructions,
            fleets,
            reports,
            bodies: owned,
            inventories,
            research,
            destinations,
        };
        let snapshot = crate::snapshots::wrap(&mut tx, universe, player, snapshot).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(snapshot)
    }
}
