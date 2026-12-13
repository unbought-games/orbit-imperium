use crate::*;
pub trait IdentityStore: Send + Sync {
    fn capture_community_history(
        &self,
        _account: AccountId,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Ok(()) }
    }
    fn alliance_universe(
        &self,
        _alliance: uuid::Uuid,
    ) -> impl std::future::Future<Output = Result<Option<UniverseId>, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn alliance_cosmetic_grants(
        &self,
        _alliance: uuid::Uuid,
    ) -> impl std::future::Future<Output = Result<Vec<(String, String)>, StoreError>> + Send {
        async { Ok(vec![]) }
    }
    fn player_preferences(
        &self,
        _binding: Binding,
        _preferences: Option<PlayerPreferences>,
    ) -> impl std::future::Future<Output = Result<PlayerPreferences, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }

    fn empire_identities(
        &self,
        _players: Vec<PlayerId>,
    ) -> impl std::future::Future<
        Output = Result<std::collections::BTreeMap<PlayerId, EmpireIdentityRecord>, StoreError>,
    > + Send {
        async { Ok(Default::default()) }
    }
    fn edit_empire_identity(
        &self,
        _account: AccountId,
        _player: uuid::Uuid,
        _command: ProfileCommand,
        _access: IdentityAccess<'_>,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }

    fn archive_scope(
        &self,
        _resource: ArchiveResource,
    ) -> impl std::future::Future<Output = Result<ArchiveScope, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn empire_profile(
        &self,
        _viewer: Option<AccountId>,
        _player: uuid::Uuid,
        _query: HistoryQuery,
    ) -> impl std::future::Future<Output = Result<EmpireProfile, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn orbit_profile(
        &self,
        _viewer: Option<AccountId>,
        _profile: Option<uuid::Uuid>,
    ) -> impl std::future::Future<Output = Result<OrbitProfile, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn history_detail(
        &self,
        _viewer: Option<AccountId>,
        _event: uuid::Uuid,
        _publication: bool,
    ) -> impl std::future::Future<Output = Result<HistoricalDetail, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn edit_empire_profile(
        &self,
        _account: AccountId,
        _player: uuid::Uuid,
        _command: ProfileCommand,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }

    fn recent_authentication(
        &self,
        _digest: &str,
    ) -> impl std::future::Future<Output = Result<bool, StoreError>> + Send {
        async { Ok(false) }
    }
    fn ship_appearance_snapshot(
        &self,
        _b: Binding,
    ) -> impl std::future::Future<Output = Result<ShipAppearanceSnapshot, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn change_ship_appearance(
        &self,
        _b: Binding,
        _request: uuid::Uuid,
        _action: ShipAppearanceAction,
        _environment: ShipRenderEnvironment,
    ) -> impl std::future::Future<Output = Result<(), ServiceError>> + Send {
        async { Err(ServiceError::Unavailable) }
    }
    fn ship_artifact(
        &self,
        _account: AccountId,
        _id: uuid::Uuid,
    ) -> impl std::future::Future<Output = Result<Vec<ShipStoredVariant>, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn insignia_library(
        &self,
        _binding: Binding,
    ) -> impl std::future::Future<Output = Result<InsigniaLibrary, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn change_insignia(
        &self,
        _binding: Binding,
        _action: InsigniaAction,
        _catalog: &InsigniaCatalog,
        _policy: CosmeticPolicy,
        _evidence: SupporterEvidence,
    ) -> impl std::future::Future<Output = Result<(), ServiceError>> + Send {
        async { Err(ServiceError::Unavailable) }
    }
    fn equipped_insignias(
        &self,
        _universe: UniverseId,
        _players: Vec<PlayerId>,
    ) -> impl std::future::Future<Output = Result<EquippedInsignias, StoreError>> + Send {
        async { Ok(Default::default()) }
    }

    fn create_player_key(
        &self,
        _p: Principal,
        _name: &str,
        _digest: &str,
    ) -> impl Future<Output = Result<PlayerApiKey, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn list_player_keys(
        &self,
        _p: Principal,
    ) -> impl Future<Output = Result<Vec<PlayerApiKey>, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn rename_player_key(
        &self,
        _p: Principal,
        _id: uuid::Uuid,
        _name: &str,
    ) -> impl Future<Output = Result<PlayerApiKey, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn revoke_player_key(
        &self,
        _p: Principal,
        _id: uuid::Uuid,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn authenticate_player_key(
        &self,
        _digest: &str,
    ) -> impl Future<Output = Result<Option<AuthenticatedPlayerKey>, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn authenticate_machine(
        &self,
        _digest: &str,
    ) -> impl std::future::Future<Output = Result<Option<AuthenticatedSession>, StoreError>> + Send
    {
        async { Ok(None) }
    }
    fn bot_status(
        &self,
        _principal: Principal,
    ) -> impl std::future::Future<Output = Result<BotStatus, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn retire_bot(
        &self,
        _principal: Principal,
        _reason: &str,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }

    fn player_identities(
        &self,
        _universe: UniverseId,
        _players: Vec<PlayerId>,
    ) -> impl std::future::Future<Output = Result<Vec<PlayerIdentity>, StoreError>> + Send {
        async { Ok(vec![]) }
    }
    fn universe_summaries(
        &self,
    ) -> impl std::future::Future<Output = Result<Vec<UniverseSummary>, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn save_oidc_login(
        &self,
        _t: unbought_auth::LoginTransaction,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn consume_oidc_login(
        &self,
        _issuer: &str,
        _client: &str,
        _state: &str,
        _browser: &str,
        _now: i64,
    ) -> impl std::future::Future<
        Output = Result<Option<unbought_auth::LoginTransaction>, StoreError>,
    > + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn complete_oidc_login(
        &self,
        _tokens: unbought_auth::Tokens,
        _digest: &str,
        _csrf: &str,
        _previous: Option<String>,
    ) -> impl std::future::Future<Output = Result<AuthenticatedSession, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn complete_oidc_login_attributed(
        &self,
        tokens: unbought_auth::Tokens,
        digest: &str,
        csrf: &str,
        previous: Option<String>,
        _attribution: Option<serde_json::Value>,
    ) -> impl std::future::Future<Output = Result<AuthenticatedSession, StoreError>> + Send {
        self.complete_oidc_login(tokens, digest, csrf, previous)
    }
    fn complete_native_login(
        &self,
        _tokens: unbought_auth::Tokens,
        _handoff: NativeHandoff<'_>,
        _attribution: Option<serde_json::Value>,
    ) -> impl std::future::Future<Output = Result<AuthenticatedSession, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn exchange_native_code(
        &self,
        _code_digest: &str,
        _challenge: &str,
        _bearer_digest: &str,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn native_session_digest(
        &self,
        _bearer_digest: &str,
    ) -> impl std::future::Future<Output = Result<String, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn revoke_native_devices(
        &self,
        _account: AccountId,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn revalidate_oidc(
        &self,
        _digest: &str,
        _rp: &unbought_auth::RelyingParty,
    ) -> impl std::future::Future<Output = Result<unbought_auth::Identity, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn oidc_session_metadata(
        &self,
        _digest: &str,
    ) -> impl std::future::Future<Output = Result<Option<OidcSessionMetadata>, StoreError>> + Send
    {
        async { Ok(None) }
    }
    fn revoke_oidc(
        &self,
        _issuer: &str,
        _client: &str,
        _event: unbought_auth::Logout,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn enroll_oidc_attributed(
        &self,
        account: AccountId,
        policy: SignupPolicy,
        intent: Option<RecruitmentIntent>,
        epoch: Option<Epoch>,
        _attribution: Option<serde_json::Value>,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async move {
            if let Some(epoch) = epoch {
                self.enroll_oidc_at_epoch(account, policy, intent, epoch)
                    .await
            } else {
                self.enroll_oidc_with_recruitment(account, policy, intent)
                    .await
            }
        }
    }
    fn enroll_oidc_with_recruitment(
        &self,
        account: AccountId,
        policy: SignupPolicy,
        intent: Option<RecruitmentIntent>,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async move {
            if intent.is_some() {
                return Err(StoreError::UnsupportedProtocol);
            }
            self.enroll_oidc(account, policy).await
        }
    }
    fn enroll_oidc(
        &self,
        _account: AccountId,
        _policy: SignupPolicy,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }

    /// Resolve only a currently valid, game-owned issuance binding.
    fn game_invitation_destination(
        &self,
        _code: &str,
        _issuer: &str,
    ) -> impl std::future::Future<Output = Result<Option<GameInvitationBinding>, StoreError>> + Send
    {
        async { Ok(None) }
    }
    fn enroll_oidc_at_epoch(
        &self,
        _account: AccountId,
        _policy: SignupPolicy,
        _intent: Option<RecruitmentIntent>,
        _epoch: Epoch,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }

    /// Persisted universe policy. None is reserved for explicitly configured
    /// legacy stores and fixture adapters; production storage fails if absent.
    fn universe_policy(
        &self,
        _universe: UniverseId,
    ) -> impl std::future::Future<Output = Result<Option<UniversePolicy>, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn register(
        &self,
        registration: Registration,
    ) -> impl std::future::Future<Output = Result<AuthenticatedSession, StoreError>> + Send;
    fn find_credentials(
        &self,
        name: &str,
    ) -> impl std::future::Future<Output = Result<Option<Credentials>, StoreError>> + Send;
    fn create_session(
        &self,
        account: AccountId,
        digest: &str,
        csrf: &str,
        previous: Option<String>,
    ) -> impl std::future::Future<Output = Result<AuthenticatedSession, StoreError>> + Send;
    fn lookup_session(
        &self,
        digest: &str,
    ) -> impl std::future::Future<Output = Result<Option<AuthenticatedSession>, StoreError>> + Send;
    fn lookup_session_for(
        &self,
        digest: &str,
        _purpose: SessionRead,
    ) -> impl Future<Output = Result<Option<AuthenticatedSession>, StoreError>> + Send {
        self.lookup_session(digest)
    }
    /// Called only by the CSRF-protected foreground activity endpoint.
    fn renew_session(
        &self,
        _digest: &str,
        _rp: Option<&unbought_auth::RelyingParty>,
    ) -> impl std::future::Future<Output = Result<i64, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn revoke_session(
        &self,
        digest: &str,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send;
}
pub trait GameStore: Send + Sync {
    fn opening_mail(
        &self,
        _u: UniverseId,
        _digest: &str,
        _op: OpeningMail,
    ) -> impl Future<Output = Result<serde_json::Value, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn opening_salvage(
        &self,
        _binding: Binding,
        _action: SalvageAction,
    ) -> impl Future<Output = Result<serde_json::Value, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn opening_status(
        &self,
        _binding: Binding,
        _discover: bool,
    ) -> impl Future<Output = Result<OpeningStatus, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn bootstrap_player_policy(
        &self,
        _p: Principal,
    ) -> impl Future<Output = Result<player_permissions::PlayerAccessPolicy, StoreError>> + Send
    {
        async { Err(StoreError::Unavailable) }
    }
    fn newspaper_enabled(&self) -> bool {
        false
    }

    fn public_observation(
        &self,
        _universe: UniverseId,
        _feed: PublicFeed,
    ) -> impl std::future::Future<Output = Result<PublicObservation, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }

    fn shared_report_universe(
        &self,
        _token: uuid::Uuid,
    ) -> impl std::future::Future<Output = Result<Option<UniverseId>, StoreError>> + Send {
        async { Ok(None) }
    }

    fn bound_machine_admit4(
        &self,
        _e: CommandEnvelopeV4,
    ) -> impl std::future::Future<Output = Result<BoundReceipt, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }

    fn bot_world_query(
        &self,
        _q: WorldQuery,
    ) -> impl std::future::Future<
        Output = Result<Option<ReadSnapshot<BoundWorld<serde_json::Value>>>, StoreError>,
    > + Send {
        async { Ok(None) }
    }
    /// Revalidate a long-lived stream and bound how long it may wait without a wake.
    fn update_stream_recheck(
        &self,
        b: Binding,
    ) -> impl Future<Output = Result<std::time::Duration, StoreError>> + Send {
        async move {
            if self.current_binding(b.account, b.universe).await?.0 != b {
                return Err(StoreError::EpochChanged);
            }
            self.bot_observe(b).await?;
            Ok(std::time::Duration::from_secs(1))
        }
    }
    fn bot_observe(
        &self,
        _b: Binding,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Ok(()) }
    }
    fn report_share_request(
        &self,
        report: ReportId,
        q: ReportShareRequest,
    ) -> impl std::future::Future<Output = Result<ReportShareStatus, StoreError>> + Send {
        self.report_share(q.context.binding, report, q.action)
    }

    fn press_public(
        &self,
        _u: UniverseId,
        _query: PublicPressQuery,
    ) -> impl Future<Output = Result<PublicPressView, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn press_art_object_key(
        &self,
        _universe: UniverseId,
        _clipping: uuid::Uuid,
    ) -> impl Future<Output = Result<String, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn press_query(
        &self,
        _q: PressQueryRequest,
    ) -> impl Future<Output = Result<PressView, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn press_command(
        &self,
        _q: PressCommandRequest,
    ) -> impl Future<Output = Result<PressReceipt, StoreError>> + Send {
        async { Err(StoreError::NotFound) }
    }
    fn chat_query(
        &self,
        _q: ChatQueryRequest,
    ) -> impl Future<Output = Result<ChatView, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn chat_command(
        &self,
        _q: ChatCommandRequest,
    ) -> impl Future<Output = Result<ChatCommandResult, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn social_query(
        &self,
        _q: SocialQueryRequest,
    ) -> impl std::future::Future<Output = Result<SocialView, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn social_command(
        &self,
        _q: SocialCommandRequest,
    ) -> impl std::future::Future<Output = Result<SocialCommandResult, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn alliance_media(
        &self,
        _binding: Binding,
        _alliance: uuid::Uuid,
        _action: MediaOperation,
    ) -> impl std::future::Future<Output = Result<AllianceMediaLibrary, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn alliance_media_read(
        &self,
        _universe: UniverseId,
        _id: uuid::Uuid,
        _account: Option<AccountId>,
    ) -> impl std::future::Future<Output = Result<AllianceMedia, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn alliance_query(
        &self,
        _q: AllianceQueryRequest,
    ) -> impl std::future::Future<Output = Result<AllianceView, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn alliance_command(
        &self,
        _q: AllianceCommandRequest,
    ) -> impl std::future::Future<Output = Result<AllianceCommandResult, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn recruitment_directory(
        &self,
        _universe: UniverseId,
        _query: RecruitmentSearch,
    ) -> impl std::future::Future<Output = Result<RecruitmentDirectory, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn alliance_invitation(
        &self,
        _universe: UniverseId,
        _token: uuid::Uuid,
    ) -> impl std::future::Future<Output = Result<PublicAlliance, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn public_alliance(
        &self,
        _universe: UniverseId,
        _alliance: uuid::Uuid,
    ) -> impl std::future::Future<Output = Result<PublicAlliance, StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }

    /// Anonymous appearance lookup. This intentionally exposes only share-card identity.
    fn location_appearance(
        &self,
        _universe_slug: &str,
        _coordinates: LocationCoordinates,
        _kind: LocationBodyKind,
    ) -> impl std::future::Future<Output = Result<Option<LocationAppearance>, StoreError>> + Send
    {
        async { Err(StoreError::Unavailable) }
    }

    fn ranking_facts(
        &self,
        _binding: Binding,
    ) -> impl std::future::Future<Output = Result<RankingFacts, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }

    /// Current public labels for body IDs already exposed by the viewer's fleets.
    fn public_fleet_destinations(
        &self,
        _binding: Binding,
        _bodies: Vec<BodyId>,
    ) -> impl std::future::Future<Output = Result<Vec<orbit_engine::PublicDestination>, StoreError>> + Send
    {
        async { Err(StoreError::Unavailable) }
    }

    /// The viewer's arrival status, join time, and chosen looks for `bodies`.
    fn arrival_presentation(
        &self,
        _binding: Binding,
        _bodies: Vec<BodyId>,
    ) -> impl std::future::Future<Output = Result<ArrivalPresentation, StoreError>> + Send {
        async { Ok(ArrivalPresentation::default()) }
    }
    /// Public chosen looks for bodies already exposed by an authorized projection.
    fn body_appearances(
        &self,
        _binding: Binding,
        _bodies: Vec<BodyId>,
    ) -> impl std::future::Future<Output = Result<BodyAppearances, StoreError>> + Send {
        async { Ok(BodyAppearances::new()) }
    }
    fn set_body_appearance(
        &self,
        _binding: Binding,
        _body: BodyId,
        _slot: u8,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn set_arrival_recruitment(
        &self,
        _binding: Binding,
        _intent: Option<RecruitmentIntent>,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::UnsupportedProtocol) }
    }
    fn complete_arrival(
        &self,
        _binding: Binding,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }

    /// Public usernames only, for IDs already exposed by an authorized projection.
    fn public_player_names(
        &self,
        _binding: Binding,
        _players: Vec<PlayerId>,
    ) -> impl std::future::Future<Output = Result<PublicPlayerNames, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }

    fn bound_world_query(
        &self,
        binding: Binding,
        _query: WorldQueryKind,
    ) -> impl std::future::Future<Output = Result<ReadSnapshot<(QuoteSnapshot, i64)>, StoreError>> + Send
    {
        self.bound_world(binding)
    }
    fn bound_presence4(
        &self,
        _e: CommandEnvelopeV4,
    ) -> impl std::future::Future<Output = Result<BoundReceipt, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn bound_admit4(
        &self,
        _pair: ForegroundAction,
    ) -> impl std::future::Future<Output = Result<BoundReceipt, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn bound_world(
        &self,
        _binding: Binding,
    ) -> impl std::future::Future<Output = Result<ReadSnapshot<(QuoteSnapshot, i64)>, StoreError>> + Send
    {
        async { Err(StoreError::Unavailable) }
    }
    fn mark_inbox_read(
        &self,
        _q: InboxReadRequest,
    ) -> impl std::future::Future<Output = Result<ReportsReadResult, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn mark_reports_read(
        &self,
        _q: ReportsReadRequest,
    ) -> impl std::future::Future<Output = Result<ReportsReadResult, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn world_reports(
        &self,
        _q: ReportsQuery4,
    ) -> impl std::future::Future<Output = Result<ReadSnapshot<(ReportsPage4, i64)>, StoreError>> + Send
    {
        async { Err(StoreError::Unavailable) }
    }
    fn player_alliances(
        &self,
        _binding: Binding,
        _players: Vec<PlayerId>,
    ) -> impl std::future::Future<Output = Result<PublicPlayerAlliances, StoreError>> + Send {
        async { Ok(Default::default()) }
    }
    fn report_share(
        &self,
        _binding: Binding,
        _report: orbit_engine::ReportId,
        _action: ReportShareAction,
    ) -> impl std::future::Future<Output = Result<ReportShareStatus, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn shared_report(
        &self,
        _token: uuid::Uuid,
    ) -> impl std::future::Future<Output = Result<SharedReport, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn world_report(
        &self,
        _b: Binding,
        _id: orbit_engine::ReportId,
    ) -> impl std::future::Future<
        Output = Result<ReadSnapshot<(ReportDetail4, i64, i64)>, StoreError>,
    > + Send {
        async { Err(StoreError::Unavailable) }
    }

    fn bound_admit3(
        &self,
        _e: CommandEnvelopeV3,
    ) -> impl std::future::Future<Output = Result<BoundReceipt, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn current_binding(
        &self,
        _account: AccountId,
        _u: UniverseId,
    ) -> impl std::future::Future<Output = Result<(Binding, i64), StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn bound_view(
        &self,
        _binding: Binding,
    ) -> impl std::future::Future<Output = Result<ReadSnapshot<ViewerSnapshot>, StoreError>> + Send
    {
        async { Err(StoreError::Unavailable) }
    }
    fn bound_quote(
        &self,
        _binding: Binding,
        _request: &QuoteRequest,
    ) -> impl std::future::Future<Output = Result<ReadSnapshot<(QuoteSnapshot, i64)>, StoreError>> + Send
    {
        async { Err(StoreError::Unavailable) }
    }
    fn bound_admit(
        &self,
        _envelope: CommandEnvelopeV2,
    ) -> impl std::future::Future<Output = Result<BoundReceipt, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }
    fn bound_receipt(
        &self,
        _binding: Binding,
        _id: CommandId,
    ) -> impl std::future::Future<Output = Result<BoundReceipt, StoreError>> + Send {
        async { Err(StoreError::Unavailable) }
    }

    fn admit(
        &self,
        actor: Actor,
        universe: UniverseId,
        envelope: CommandEnvelope,
    ) -> impl std::future::Future<Output = Result<Receipt, StoreError>> + Send;
    fn receipt(
        &self,
        actor: Actor,
        universe: UniverseId,
        id: CommandId,
    ) -> impl std::future::Future<Output = Result<Receipt, StoreError>> + Send;
    fn claim_next(
        &self,
        universe: UniverseId,
        worker: WorkerId,
    ) -> impl std::future::Future<Output = Result<Option<Claim>, StoreError>> + Send;
    fn load_claim(
        &self,
        claim: &Claim,
    ) -> impl std::future::Future<Output = Result<ClaimSnapshot, StoreError>> + Send;
    fn renew_claim(
        &self,
        claim: &Claim,
    ) -> impl std::future::Future<Output = Result<Claim, StoreError>> + Send;
    fn commit_claim(
        &self,
        claim: &Claim,
        result: orbit_engine::TransitionResult,
    ) -> impl std::future::Future<Output = Result<CommitOutcome, StoreError>> + Send;
    fn fail_claim(
        &self,
        claim: &Claim,
        error: &orbit_engine::InvariantError,
    ) -> impl std::future::Future<Output = Result<(), StoreError>> + Send;
    fn load_quote(
        &self,
        actor: Actor,
        universe: UniverseId,
        request: &QuoteRequest,
    ) -> impl std::future::Future<Output = Result<QuoteSnapshot, StoreError>> + Send;
    fn member_protocol(
        &self,
        account: AccountId,
        universe: UniverseId,
    ) -> impl Future<Output = Result<i32, StoreError>> + Send {
        async move {
            self.current_binding(account, universe).await?;
            Ok(self.load_rules(universe).await?.protocol())
        }
    }
    fn load_rules(
        &self,
        universe: UniverseId,
    ) -> impl std::future::Future<Output = Result<orbit_engine::Ruleset, StoreError>> + Send;

    fn ready(&self) -> impl std::future::Future<Output = Result<(), StoreError>> + Send;
    fn load_view(
        &self,
        actor: Actor,
        universe: UniverseId,
    ) -> impl std::future::Future<Output = Result<ViewerSnapshot, StoreError>> + Send;
}
