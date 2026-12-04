use crate::*;
use orbit_application::*;
use sqlx::Row;
async fn memberships(
    connection: &mut sqlx::PgConnection,
    account: AccountId,
    purpose: SessionRead,
) -> Result<Vec<Membership>, StoreError> {
    sqlx::query(match purpose {
        SessionRead::Identity => "SELECT m.universe,m.player,u.name,NULL::jsonb AS player_access FROM universe_memberships m JOIN universes u ON u.id=m.universe WHERE m.account=$1 ORDER BY m.universe",
        SessionRead::Gameplay => include_str!("identity/memberships.sql"),
    })
        .bind(account.0)
        .fetch_all(&mut *connection)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(|r| {
            Ok(Membership {
                player_access: r
                    .try_get::<Option<sqlx::types::Json<player_permissions::PlayerAccessPolicy>>, _>("player_access").map_err(db_error)?.map(|p| p.0),
                universe_name: r.try_get("name").map_err(db_error)?,
                universe: r
                    .try_get::<uuid::Uuid, _>("universe")
                    .map_err(db_error)?
                    .into(),
                player: r
                    .try_get::<uuid::Uuid, _>("player")
                    .map_err(db_error)?
                    .into(),
            })
        })
        .collect()
}
impl IdentityStore for PgStore {
    async fn capture_community_history(&self, account: AccountId) -> Result<(), StoreError> {
        self.community_capture_history(account).await
    }
    async fn alliance_universe(
        &self,
        alliance: uuid::Uuid,
    ) -> Result<Option<UniverseId>, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT universe FROM alliances WHERE id=$1")
                .bind(alliance)
                .fetch_optional(self.read_pool()?)
                .await
                .map_err(db_error)?
                .map(UniverseId),
        )
    }
    async fn alliance_cosmetic_grants(
        &self,
        alliance: uuid::Uuid,
    ) -> Result<Vec<(String, String)>, StoreError> {
        self.read_alliance_cosmetic_grants(alliance).await
    }
    async fn player_preferences(
        &self,
        binding: Binding,
        preferences: Option<PlayerPreferences>,
    ) -> Result<PlayerPreferences, StoreError> {
        self.query_player_preferences(binding, preferences).await
    }

    async fn empire_identities(
        &self,
        players: Vec<PlayerId>,
    ) -> Result<std::collections::BTreeMap<PlayerId, EmpireIdentityRecord>, StoreError> {
        self.read_empire_identities(players).await
    }
    async fn edit_empire_identity(
        &self,
        account: AccountId,
        player: uuid::Uuid,
        command: ProfileCommand,
        access: IdentityAccess<'_>,
    ) -> Result<(), StoreError> {
        self.write_empire_profile(account, player, command, Some(access))
            .await
    }

    async fn archive_scope(&self, resource: ArchiveResource) -> Result<ArchiveScope, StoreError> {
        let (predicate, id) = match resource {
            ArchiveResource::Profile(id) => ("e.player = $1", id),
            ArchiveResource::History(id) => (
                "e.player = (SELECT player FROM empire_history WHERE id=$1)",
                id,
            ),
        };
        let row = sqlx::query(&format!(
            "SELECT e.universe,e.player,COALESCE(p.player_access,'{{}}') AS player_access
             FROM empire_profiles e LEFT JOIN universe_policies_v2 p ON p.universe=e.universe
             WHERE {predicate}"
        ))
        .bind(id)
        .fetch_optional(self.read_pool()?)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
        Ok(ArchiveScope {
            universe: UniverseId(row.try_get("universe").map_err(db_error)?),
            player: PlayerId(row.try_get("player").map_err(db_error)?),
            policy: row
                .try_get::<sqlx::types::Json<player_permissions::PlayerAccessPolicy>, _>(
                    "player_access",
                )
                .map_err(db_error)?
                .0,
        })
    }

    async fn empire_profile(
        &self,
        viewer: Option<AccountId>,
        player: uuid::Uuid,
        query: HistoryQuery,
    ) -> Result<EmpireProfile, StoreError> {
        self.read_empire_profile(viewer, player, query).await
    }
    async fn orbit_profile(
        &self,
        viewer: Option<AccountId>,
        profile: Option<uuid::Uuid>,
    ) -> Result<OrbitProfile, StoreError> {
        self.read_orbit_profile(viewer, profile).await
    }
    async fn history_detail(
        &self,
        viewer: Option<AccountId>,
        event: uuid::Uuid,
        publication: bool,
    ) -> Result<HistoricalDetail, StoreError> {
        self.read_history_detail(viewer, event, publication).await
    }
    async fn edit_empire_profile(
        &self,
        account: AccountId,
        player: uuid::Uuid,
        command: ProfileCommand,
    ) -> Result<(), StoreError> {
        self.write_empire_profile(account, player, command, None)
            .await
    }

    async fn recent_authentication(&self, digest: &str) -> Result<bool, StoreError> {
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sessions WHERE digest=$1 AND authenticated_at>0 AND authenticated_at>=floor(extract(epoch FROM clock_timestamp())*1000)::bigint-300000 AND expires_at>floor(extract(epoch FROM clock_timestamp())*1000)::bigint)")
            .bind(digest).fetch_one(&self.pool).await.map_err(db_error)
    }
    async fn ship_appearance_snapshot(
        &self,
        b: Binding,
    ) -> Result<ShipAppearanceSnapshot, StoreError> {
        self.read_ship_appearances(b).await
    }
    async fn change_ship_appearance(
        &self,
        b: Binding,
        request: uuid::Uuid,
        action: ShipAppearanceAction,
        environment: ShipRenderEnvironment,
    ) -> Result<(), ServiceError> {
        self.write_ship_appearance(b, request, action, environment)
            .await
    }
    async fn ship_artifact(
        &self,
        account: AccountId,
        id: uuid::Uuid,
    ) -> Result<Vec<ShipStoredVariant>, StoreError> {
        self.read_ship_artifact(account, id).await
    }
    async fn insignia_library(&self, b: Binding) -> Result<InsigniaLibrary, StoreError> {
        self.read_insignia_library(b).await
    }
    async fn change_insignia(
        &self,
        b: Binding,
        a: InsigniaAction,
        catalog: &InsigniaCatalog,
        p: CosmeticPolicy,
        e: SupporterEvidence,
    ) -> Result<(), ServiceError> {
        self.write_insignia(b, a, catalog, p, e).await
    }
    async fn equipped_insignias(
        &self,
        u: UniverseId,
        p: Vec<PlayerId>,
    ) -> Result<EquippedInsignias, StoreError> {
        self.read_equipped_insignias(u, p).await
    }

    async fn create_player_key(
        &self,
        p: Principal,
        name: &str,
        digest: &str,
    ) -> Result<PlayerApiKey, StoreError> {
        crate::api_keys::create_player_key(self, p, name, digest).await
    }
    async fn list_player_keys(&self, p: Principal) -> Result<Vec<PlayerApiKey>, StoreError> {
        crate::api_keys::list_player_keys(self, p).await
    }
    async fn rename_player_key(
        &self,
        p: Principal,
        id: uuid::Uuid,
        name: &str,
    ) -> Result<PlayerApiKey, StoreError> {
        crate::api_keys::rename_player_key(self, p, id, name).await
    }
    async fn revoke_player_key(&self, p: Principal, id: uuid::Uuid) -> Result<(), StoreError> {
        crate::api_keys::revoke_player_key(self, p, id).await
    }
    async fn authenticate_player_key(
        &self,
        digest: &str,
    ) -> Result<Option<AuthenticatedPlayerKey>, StoreError> {
        crate::api_keys::authenticate_player_key(self, digest).await
    }
    async fn authenticate_machine(
        &self,
        digest: &str,
    ) -> Result<Option<AuthenticatedSession>, StoreError> {
        self.machine_session(digest).await
    }
    async fn bot_status(&self, p: Principal) -> Result<BotStatus, StoreError> {
        self.read_bot_status(p).await
    }
    async fn retire_bot(&self, p: Principal, reason: &str) -> Result<(), StoreError> {
        self.read_bot_status(p).await?;
        self.retire_bot_player(p.universe, p.player, reason).await
    }

    async fn player_identities(
        &self,
        universe: UniverseId,
        players: Vec<PlayerId>,
    ) -> Result<Vec<PlayerIdentity>, StoreError> {
        sqlx::query("SELECT m.player,a.name,i.issuer,i.subject,COALESCE(p.bots->'display','\"visible\"'::jsonb) AS bot_display,EXISTS(SELECT 1 FROM bot_participation b WHERE b.universe=m.universe AND b.player=m.player) AS bot FROM universe_memberships m JOIN accounts a ON a.id=m.account LEFT JOIN oidc_identity i ON i.account=a.id LEFT JOIN universe_policies_v2 p ON p.universe=m.universe WHERE m.universe=$1 AND m.player=ANY($2)")
            .bind(universe.0).bind(players.iter().map(|p|p.0).collect::<Vec<_>>())
            .fetch_all(self.read_pool()?).await.map_err(db_error)?
            .into_iter().map(|row| Ok(PlayerIdentity {
                kind: row.try_get::<sqlx::types::Json<BotDisplay>,_>("bot_display").map_err(db_error)?.0.public_kind(if row.try_get::<bool,_>("bot").map_err(db_error)? {PlayerKind::Bot}else{PlayerKind::Human}),
                player: PlayerId(row.try_get("player").map_err(db_error)?),
                username: row.try_get("name").map_err(db_error)?,
                issuer: row.try_get("issuer").map_err(db_error)?,
                subject: row.try_get("subject").map_err(db_error)?,
            })).collect()
    }
    async fn universe_summaries(&self) -> Result<Vec<UniverseSummary>, StoreError> {
        sqlx::query("SELECT universe, u.name FROM universe_policies_v2 p JOIN universes u ON u.id=p.universe ORDER BY u.name")
            .fetch_all(self.read_pool()?).await.map_err(db_error)?
            .into_iter().map(|r| Ok(UniverseSummary {
                universe: UniverseId(r.try_get("universe").map_err(db_error)?),
                name: r.try_get("name").map_err(db_error)?,
            })).collect()
    }
    async fn save_oidc_login(&self, t: unbought_auth::LoginTransaction) -> Result<(), StoreError> {
        self.oidc_save_login(t).await
    }
    async fn consume_oidc_login(
        &self,
        issuer: &str,
        client: &str,
        state: &str,
        browser: &str,
        now: i64,
    ) -> Result<Option<unbought_auth::LoginTransaction>, StoreError> {
        self.oidc_consume_login(issuer, client, state, browser, now)
            .await
    }
    async fn complete_oidc_login(
        &self,
        tokens: unbought_auth::Tokens,
        digest: &str,
        csrf: &str,
        previous: Option<String>,
    ) -> Result<AuthenticatedSession, StoreError> {
        self.oidc_complete(tokens, digest, csrf, previous, None, None)
            .await
    }
    async fn complete_oidc_login_attributed(
        &self,
        tokens: unbought_auth::Tokens,
        digest: &str,
        csrf: &str,
        previous: Option<String>,
        attribution: Option<serde_json::Value>,
    ) -> Result<AuthenticatedSession, StoreError> {
        self.oidc_complete(tokens, digest, csrf, previous, attribution, None)
            .await
    }
    async fn complete_native_login(
        &self,
        tokens: unbought_auth::Tokens,
        handoff: NativeHandoff<'_>,
        attribution: Option<serde_json::Value>,
    ) -> Result<AuthenticatedSession, StoreError> {
        let digest = format!("native:{}", uuid::Uuid::new_v4());
        self.oidc_complete(
            tokens,
            &digest,
            &unbought_auth::random_secret(),
            None,
            attribution,
            Some(handoff),
        )
        .await
    }
    async fn exchange_native_code(
        &self,
        code_digest: &str,
        challenge: &str,
        bearer_digest: &str,
    ) -> Result<(), StoreError> {
        self.activate_native_session(code_digest, challenge, bearer_digest)
            .await
    }
    async fn native_session_digest(&self, bearer_digest: &str) -> Result<String, StoreError> {
        sqlx::query_scalar("SELECT n.digest FROM native_player_sessions n JOIN sessions s USING(digest) WHERE n.bearer_digest=$1 AND s.expires_at>floor(extract(epoch FROM clock_timestamp())*1000)::bigint")
            .bind(bearer_digest).fetch_optional(self.read_pool()?).await.map_err(db_error)?.ok_or(StoreError::NotFound)
    }
    async fn revoke_native_devices(&self, account: AccountId) -> Result<(), StoreError> {
        sqlx::query("WITH revoked AS (DELETE FROM sessions s USING native_player_sessions n WHERE s.digest=n.digest AND s.account=$1 RETURNING s.account) SELECT pg_notify('orbit_game_updates','account:'||account::text) FROM revoked")
            .bind(account.0).execute(self.admission_pool()?).await.map_err(db_error)?;
        Ok(())
    }
    async fn revalidate_oidc(
        &self,
        digest: &str,
        rp: &unbought_auth::RelyingParty,
    ) -> Result<unbought_auth::Identity, StoreError> {
        self.oidc_revalidate(digest, rp).await
    }
    async fn oidc_session_metadata(
        &self,
        digest: &str,
    ) -> Result<Option<OidcSessionMetadata>, StoreError> {
        self.oidc_metadata(digest).await
    }
    async fn renew_session(
        &self,
        digest: &str,
        rp: Option<&unbought_auth::RelyingParty>,
    ) -> Result<i64, StoreError> {
        if let Some(rp) = rp {
            self.oidc_renew(digest, rp).await?;
            return self
                .lookup_session(digest)
                .await?
                .map(|s| s.expires_at)
                .ok_or(StoreError::Conflict);
        }
        sqlx::query_scalar("UPDATE sessions SET expires_at=floor(extract(epoch FROM clock_timestamp())*1000)::bigint+$2 WHERE digest=$1 AND expires_at>floor(extract(epoch FROM clock_timestamp())*1000)::bigint RETURNING expires_at")
            .bind(digest).bind(i64::from(SESSION_IDLE_SECONDS) * 1000)
            .fetch_optional(self.admission_pool()?).await.map_err(db_error)?.ok_or(StoreError::Conflict)
    }
    async fn revoke_oidc(
        &self,
        issuer: &str,
        client: &str,
        event: unbought_auth::Logout,
    ) -> Result<(), StoreError> {
        self.oidc_revoke(issuer, client, event).await
    }
    async fn enroll_oidc_attributed(
        &self,
        account: AccountId,
        policy: SignupPolicy,
        recruitment: Option<RecruitmentIntent>,
        epoch: Option<Epoch>,
        attribution: Option<serde_json::Value>,
    ) -> Result<(), StoreError> {
        self.enroll_oidc_expected(account, policy, recruitment, epoch, attribution)
            .await
    }
    async fn enroll_oidc(
        &self,
        account: AccountId,
        policy: SignupPolicy,
    ) -> Result<(), StoreError> {
        self.enroll_oidc_with_recruitment(account, policy, None)
            .await
    }
    async fn enroll_oidc_with_recruitment(
        &self,
        account: AccountId,
        policy: SignupPolicy,
        recruitment: Option<RecruitmentIntent>,
    ) -> Result<(), StoreError> {
        self.enroll_oidc_expected(account, policy, recruitment, None, None)
            .await
    }
    async fn game_invitation_destination(
        &self,
        code: &str,
        issuer: &str,
    ) -> Result<Option<GameInvitationBinding>, StoreError> {
        PgStore::game_invitation_destination(self, code, issuer).await
    }
    async fn enroll_oidc_at_epoch(
        &self,
        account: AccountId,
        policy: SignupPolicy,
        recruitment: Option<RecruitmentIntent>,
        epoch: Epoch,
    ) -> Result<(), StoreError> {
        self.enroll_oidc_expected(account, policy, recruitment, Some(epoch), None)
            .await
    }

    async fn universe_policy(
        &self,
        universe: UniverseId,
    ) -> Result<Option<UniversePolicy>, StoreError> {
        let mut tx = self.bounded_policy_tx(self.read_pool()?).await?;
        Ok(self
            .read_policy(&mut tx, universe, false)
            .await?
            .map(|d| d.policy))
    }

    async fn register(
        &self,
        registration: Registration,
    ) -> Result<AuthenticatedSession, StoreError> {
        self.enroll(registration).await
    }
    async fn find_credentials(&self, name: &str) -> Result<Option<Credentials>, StoreError> {
        let mut connection = self.acquire_pool(self.read_pool()?).await?;
        sqlx::query(
            "SELECT id,password_hash FROM accounts WHERE name=$1 AND password_hash NOT LIKE '!%'",
        )
        .bind(name)
        .fetch_optional(&mut *connection)
        .await
        .map_err(db_error)?
        .map(|r| {
            Ok(Credentials {
                account: r.try_get::<uuid::Uuid, _>("id").map_err(db_error)?.into(),
                password_hash: r.try_get("password_hash").map_err(db_error)?,
            })
        })
        .transpose()
    }
    async fn create_session(
        &self,
        account: AccountId,
        digest: &str,
        csrf: &str,
        previous: Option<String>,
    ) -> Result<AuthenticatedSession, StoreError> {
        let mut tx = self.begin_tx(self.admission_pool()?).await?;
        if let Some(old) = previous {
            sqlx::query("WITH revoked AS (DELETE FROM sessions WHERE digest=$1 RETURNING account) SELECT pg_notify('orbit_game_updates','account:'||account::text) FROM revoked")
                .bind(old)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
        }
        let expires:i64=sqlx::query_scalar("INSERT INTO sessions(digest,account,csrf,expires_at,authenticated_at) VALUES($1,$2,$3,floor(extract(epoch FROM clock_timestamp())*1000)::bigint+2592000000,floor(extract(epoch FROM clock_timestamp())*1000)::bigint) RETURNING expires_at").bind(digest).bind(account.0).bind(csrf).fetch_one(&mut *tx).await.map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        let mut connection = self.acquire_pool(self.read_pool()?).await?;
        Ok(AuthenticatedSession {
            account,
            csrf: csrf.into(),
            expires_at: expires,
            memberships: memberships(&mut connection, account, SessionRead::Identity).await?,
        })
    }
    async fn lookup_session(
        &self,
        digest: &str,
    ) -> Result<Option<AuthenticatedSession>, StoreError> {
        self.lookup_session_for(digest, SessionRead::Identity).await
    }
    async fn lookup_session_for(
        &self,
        digest: &str,
        purpose: SessionRead,
    ) -> Result<Option<AuthenticatedSession>, StoreError> {
        let mut connection = self.acquire_pool(self.read_pool()?).await?;
        let row=sqlx::query("SELECT account,csrf,expires_at FROM sessions WHERE digest=$1 AND expires_at>floor(extract(epoch FROM clock_timestamp())*1000)::bigint").bind(digest).fetch_optional(&mut *connection).await.map_err(db_error)?;
        let Some(r) = row else { return Ok(None) };
        let account = AccountId(r.try_get("account").map_err(db_error)?);
        Ok(Some(AuthenticatedSession {
            account,
            csrf: r.try_get("csrf").map_err(db_error)?,
            expires_at: r.try_get("expires_at").map_err(db_error)?,
            memberships: memberships(&mut connection, account, purpose).await?,
        }))
    }
    async fn revoke_session(&self, digest: &str) -> Result<(), StoreError> {
        let mut connection = self.acquire_pool(self.admission_pool()?).await?;
        sqlx::query("WITH revoked AS (DELETE FROM sessions WHERE digest=$1 RETURNING account) SELECT pg_notify('orbit_game_updates','account:'||account::text) FROM revoked")
            .bind(digest)
            .execute(&mut *connection)
            .await
            .map_err(db_error)?;
        Ok(())
    }
}

impl PgStore {
    async fn enroll_oidc_expected(
        &self,
        account: AccountId,
        policy: SignupPolicy,
        recruitment: Option<RecruitmentIntent>,
        epoch: Option<Epoch>,
        attribution: Option<serde_json::Value>,
    ) -> Result<(), StoreError> {
        let mut c = self.acquire_pool(self.read_pool()?).await?;
        let name: String = sqlx::query_scalar("SELECT name FROM accounts WHERE id=$1")
            .bind(account.0)
            .fetch_one(&mut *c)
            .await
            .map_err(db_error)?;
        drop(c);
        let digest = unbought_auth::digest(&unbought_auth::random_secret());
        self.enroll_inner(
            Registration {
                recruitment,
                name,
                password_hash: "!oidc".into(),
                policy,
                digest: digest.clone(),
                csrf: unbought_auth::random_secret(),
                previous: None,
            },
            Some(account),
            None,
            epoch,
            attribution,
        )
        .await?;
        self.revoke_session(&digest).await
    }
}
