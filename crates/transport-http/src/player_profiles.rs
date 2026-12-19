use super::*;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    sync::Mutex as StdMutex,
};
use unbought_auth::{ProfileError, ProfileSnapshot, PublicProfile, PublicProfileClient};

#[derive(Clone, Serialize)]
pub struct PlayerDisplay {
    #[serde(skip_serializing_if = "Option::is_none")]
    war_with_viewer: Option<WarWindow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    marks: Option<Vec<CosmeticMark>>,
    #[serde(skip)]
    pub(super) account_cosmetics: Option<AccountCosmeticObservation>,
    #[serde(skip)]
    access_known: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    identity: Option<EmpireIdentity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<TitleDisplay>,
    #[serde(skip_serializing_if = "Option::is_none")]
    insignia: Option<super::insignias::InsigniaAppearance>,
    pub(super) kind: PlayerKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    alliance: Option<AllianceIdentity>,
    pub(super) player: PlayerId,
    pub(super) username: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) supporter_tier: Option<u8>,
    observed_at: i64,
    expires_at: i64,
}
impl PlayerDisplay {
    pub(super) fn evidence(&self) -> SupporterEvidence {
        SupporterEvidence {
            known: self.account_cosmetics.is_some() || self.access_known,
            active: self
                .account_cosmetics
                .as_ref()
                .map_or(self.supporter_tier.is_some(), |o| o.membership),
            expires_at: self
                .account_cosmetics
                .as_ref()
                .map_or(self.expires_at, |o| o.expires_at),
        }
    }
}
#[derive(Serialize)]
struct PlayerProfiles {
    binding: Binding,
    request_id: uuid::Uuid,
    players: Vec<PlayerDisplay>,
}

// Cached Accounts observations, never persisted game state. A missing profile
// is a successful negative observation and is retried after one minute.
#[derive(Clone)]
struct Cached {
    profile: Option<PublicProfile>,
    observed_at: i64,
}
impl Cached {
    fn expires_at(&self) -> i64 {
        self.profile
            .as_ref()
            .map_or(self.observed_at.saturating_add(60), |p| p.expires_at)
    }
}
#[derive(Default)]
struct CacheState {
    entries: BTreeMap<String, Cached>,
    retry_at: i64,
    generation: u64,
}
#[derive(Default)]
struct ProfileCache {
    state: StdMutex<CacheState>,
    refresh: Mutex<()>,
}
impl ProfileCache {
    fn invalidate(&self, subject: &str) {
        let mut state = self.state.lock().unwrap();
        state.entries.remove(subject);
        // Fence a response already in flight when a new sign-in completes.
        state.generation = state.generation.wrapping_add(1);
    }
    fn current(&self, subjects: &[String], now: i64) -> BTreeMap<String, Cached> {
        let state = self.state.lock().unwrap();
        subjects
            .iter()
            .filter_map(|subject| {
                state
                    .entries
                    .get(subject)
                    .filter(|entry| entry.expires_at() > now)
                    .map(|entry| (subject.clone(), entry.clone()))
            })
            .collect()
    }
    async fn resolve<F, Fut>(
        &self,
        subjects: &[String],
        now: impl Fn() -> i64,
        fetch: F,
    ) -> BTreeMap<String, Cached>
    where
        F: Fn(Vec<String>) -> Fut,
        Fut: Future<Output = Result<ProfileSnapshot, ProfileError>>,
    {
        let current = self.current(subjects, now());
        if subjects.iter().all(|s| current.contains_key(s)) {
            return current;
        }
        // These requests are separate from gameplay. Briefly share the active
        // refresh so simultaneous self/Galaxy reads both receive fresh profiles.
        let Ok(_permit) =
            tokio::time::timeout(std::time::Duration::from_secs(5), self.refresh.lock()).await
        else {
            return self.current(subjects, now());
        };
        let (missing, retry_at) = {
            let mut state = self.state.lock().unwrap();
            state.entries.retain(|_, entry| entry.expires_at() > now());
            let missing = subjects
                .iter()
                .filter(|s| !state.entries.contains_key(*s))
                .cloned()
                .collect::<Vec<_>>();
            (missing, state.retry_at)
        };
        if retry_at > now() {
            return self.current(subjects, now());
        }
        for chunk in missing.chunks(100) {
            let generation = self.state.lock().unwrap().generation;
            match fetch(chunk.to_vec()).await {
                Ok(snapshot) => {
                    let mut profiles: BTreeMap<_, _> = snapshot
                        .profiles
                        .into_iter()
                        .map(|p| (p.subject.clone(), p))
                        .collect();
                    let mut state = self.state.lock().unwrap();
                    if state.generation != generation {
                        continue;
                    }
                    for subject in chunk {
                        let entry = Cached {
                            profile: profiles.remove(subject),
                            observed_at: snapshot.observed_at,
                        };
                        if entry.expires_at() > now() {
                            state.entries.insert(subject.clone(), entry);
                        }
                    }
                    // Each router owns exactly one issuer/client/credential scope.
                    while state.entries.len() > 4096 {
                        state.entries.pop_first();
                    }
                }
                Err(error) => {
                    let delay = match error {
                        ProfileError::RateLimited { retry_after } => {
                            retry_after.as_secs().max(1).min(i64::MAX as u64) as i64
                        }
                        _ => 30,
                    };
                    self.state.lock().unwrap().retry_at = now().saturating_add(delay);
                    break;
                }
            }
        }
        self.current(subjects, now())
    }
}

#[derive(Clone)]
pub struct AccountProfiles {
    rewards: Option<Arc<AccountRewardsClient>>,
    issuer: String,
    client: Arc<PublicProfileClient>,
    cache: Arc<ProfileCache>,
}
impl PublicCosmeticEvidenceSource for AccountProfiles {
    fn resolve<'a>(
        &'a self,
        identity: PlayerIdentity,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = PublicCosmeticEvidence> + Send + 'a>>
    {
        Box::pin(async move {
            match self.display(vec![identity]).await.pop() {
                Some(display) => (display.evidence(), display.account_cosmetics),
                None => Default::default(),
            }
        })
    }
}

impl AccountProfiles {
    pub fn with_rewards(mut self, rewards: Arc<AccountRewardsClient>) -> Self {
        self.rewards = Some(rewards);
        self
    }
    pub(super) fn signed_in(&self, identity: &unbought_auth::Identity) {
        if identity.issuer == self.issuer {
            self.cache.invalidate(&identity.subject);
            if let Some(rewards) = &self.rewards {
                rewards.invalidate(&identity.subject);
            }
        }
    }
    pub fn new(api_url: &str, issuer: &str, credential: &str) -> Result<Self, ProfileError> {
        Ok(Self {
            rewards: None,
            issuer: issuer.into(),
            client: Arc::new(PublicProfileClient::new(api_url, issuer, credential)?),
            cache: Arc::new(ProfileCache::default()),
        })
    }
    pub(super) async fn display(&self, identities: Vec<PlayerIdentity>) -> Vec<PlayerDisplay> {
        let subjects: Vec<_> = identities
            .iter()
            .filter(|i| i.issuer.as_deref() == Some(&self.issuer))
            .filter_map(|i| i.subject.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let (cached, observations) = tokio::join!(
            self.cache
                .resolve(&subjects, unbought_auth::now, |subjects| {
                    let client = self.client.clone();
                    async move { client.batch(&subjects).await }
                }),
            async {
                if let Some(rewards) = &self.rewards {
                    rewards.resolve_many(&subjects).await
                } else {
                    BTreeMap::new()
                }
            },
        );
        let now = unbought_auth::now();
        identities
            .into_iter()
            .map(|identity| {
                let remote =
                    identity.issuer.as_deref() == Some(&self.issuer) && identity.subject.is_some();
                let source = if remote {
                    identity.subject.as_ref().and_then(|s| cached.get(s))
                } else {
                    None
                };
                let profile = source.and_then(|entry| entry.profile.as_ref());
                let account_cosmetics = identity
                    .subject
                    .as_ref()
                    .and_then(|s| observations.get(s))
                    .cloned();
                let expires_at = source.map_or(now + 30, Cached::expires_at);
                let expires_at = account_cosmetics
                    .as_ref()
                    .map_or(expires_at, |o| o.expires_at.min(expires_at));
                PlayerDisplay {
                    war_with_viewer: None,
                    marks: None,
                    account_cosmetics,
                    identity: None,
                    title: None,
                    access_known: source.is_some(),
                    insignia: None,
                    kind: identity.kind,
                    alliance: None,
                    player: identity.player,
                    username: profile.map_or(identity.username, |p| p.username.clone()),
                    supporter_tier: profile.and_then(|p| p.supporter_tier),
                    observed_at: source
                        .map_or(if remote { 0 } else { now }, |entry| entry.observed_at),
                    expires_at,
                }
            })
            .collect()
    }
}

pub(super) async fn query<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<PlayerProfilesQuery>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true).await?.authorize(
        UniverseId(id),
        permissions::profile_source::classify(&q.source),
    )?;
    let universe = UniverseId(id);
    bound_api::path_binding(universe, q.context.binding)?;
    let principal = bound_api::principal(&session, universe)?;
    let binding = q.context.binding;
    let request_id = q.context.request_id;
    let players = s.game.visible_profile_players(principal, q).await?;
    let mut alliances = s
        .game
        .player_alliances(principal, binding, players.clone())
        .await?;
    // Release database resources before making any Accounts HTTP request.
    let mut identities = s
        .updates
        .player_identities(universe, players.clone())
        .await
        .map_err(ServiceError::from)?;
    let mapped: BTreeSet<_> = identities.iter().map(|i| i.player).collect();
    identities.extend(
        players
            .into_iter()
            .filter(|p| !mapped.contains(p))
            .map(|player| PlayerIdentity {
                kind: PlayerKind::Human,
                player,
                username: format!("Player {}", &player.0.to_string()[..8]),
                issuer: None,
                subject: None,
            }),
    );
    let mut players = if let Some(profiles) = &s.profiles {
        profiles.display(identities).await
    } else {
        let now = unbought_auth::now();
        identities
            .into_iter()
            .map(|i| PlayerDisplay {
                war_with_viewer: None,
                marks: None,
                account_cosmetics: None,
                identity: None,
                title: None,
                access_known: false,
                insignia: None,
                kind: i.kind,
                alliance: None,
                player: i.player,
                username: i.username,
                supporter_tier: None,
                observed_at: now,
                expires_at: now + 60,
            })
            .collect()
    };
    let include_insignia = h.get("x-orbit-insignia").is_some_and(|value| {
        value == "1" || value == "2" || value == "3" || value == "4" || value == "5"
    });
    let equipped = if include_insignia && s.customization.is_some() {
        s.updates
            .equipped_insignias(universe, players.iter().map(|p| p.player).collect())
            .await
            .map_err(ServiceError::from)?
    } else {
        Default::default()
    };
    let identities = if h.get("x-orbit-identity").is_some_and(|v| v == "1") {
        s.updates
            .empire_identities(players.iter().map(|p| p.player).collect())
            .await
            .map_err(ServiceError::from)?
    } else {
        Default::default()
    };
    let fallback = InsigniaCatalog::default();
    let (catalog, policy) = s
        .customization
        .as_ref()
        .map_or((&fallback, CosmeticPolicy::Unrestricted), |c| {
            (&c.catalog, c.policy)
        });
    for player in &mut players {
        let mut observed_catalog = catalog.clone();
        observed_catalog.account_observation = player.account_cosmetics.clone();
        let catalog = &observed_catalog;
        if h.get("x-orbit-rewards").is_some_and(|v| v == "1")
            && let Some(observation) = &player.account_cosmetics
        {
            player.marks = Some(
                catalog
                    .marks()
                    .iter()
                    .filter(|mark| {
                        mark.owner_kind == MarkOwner::Account
                            && observation.owns("mark", &mark.id, unbought_auth::now())
                    })
                    .cloned()
                    .collect(),
            );
            player.expires_at = player.expires_at.min(observation.expires_at);
        }
        if let Some(record) = identities.get(&player.player) {
            player.identity = Some(record.identity.clone());
            player.title = Some(effective_title(
                catalog,
                &record.identity.title_id,
                policy,
                &record.grants,
                player.evidence(),
                unbought_auth::now(),
            ));
        }
        if let Some(c) = &s.customization
            && include_insignia
        {
            let recipe = equipped.get(&player.player).map(|(recipe, grants)| {
                effective_insignia(
                    catalog,
                    recipe,
                    c.policy,
                    grants,
                    player.evidence(),
                    unbought_auth::now(),
                )
            });
            player.insignia = recipe.map(|r| {
                c.appearance(crate::insignias::profile_recipe(
                    r,
                    h.get("x-orbit-insignia").and_then(|v| v.to_str().ok()),
                ))
            });
        }
        player.alliance = alliances.remove(&player.player);
        player.war_with_viewer = player.alliance.as_ref().and_then(|a| a.war_with_viewer);
        if let Some(a) = &mut player.alliance
            && let Some(identity) = &mut a.visual_identity
        {
            super::alliance_media::effective_identity(&s, a.id, identity).await;
        }
        if h.get("x-orbit-alliance-presentation")
            .and_then(|v| v.to_str().ok())
            != Some("1")
            && let Some(a) = &mut player.alliance
        {
            a.visual_identity = None;
        }
    }
    super::alliance_media::response(
        &s,
        &h,
        PlayerProfiles {
            binding,
            request_id,
            players,
        },
    )
}

/// Decoration only after archive authorization; never resolves arbitrary subjects.
/// Removed empires use the recorded identity and have no current badge/appearance.
pub(super) async fn archive_display<S: GameStore + IdentityStore>(
    s: &HttpState<S>,
    p: &EmpireProfile,
    viewer: Option<Principal>,
) -> Result<Option<serde_json::Value>, Problem> {
    if p.removed {
        return Ok(None);
    }
    let universe = UniverseId(p.universe);
    let identities = s
        .updates
        .player_identities(universe, vec![PlayerId(p.player)])
        .await
        .map_err(ServiceError::from)?;
    let mut displays = if let Some(profiles) = &s.profiles {
        profiles.display(identities).await
    } else {
        let now = unbought_auth::now();
        identities
            .into_iter()
            .map(|i| PlayerDisplay {
                war_with_viewer: None,
                marks: None,
                account_cosmetics: None,
                identity: None,
                title: None,
                access_known: false,
                insignia: None,
                alliance: None,
                kind: i.kind,
                player: i.player,
                username: i.username,
                supporter_tier: None,
                observed_at: now,
                expires_at: now + 60,
            })
            .collect()
    };
    let Some(display) = displays.first_mut() else {
        return Ok(None);
    };
    if let Some(viewer) = viewer.filter(|v| !p.closed && v.player != PlayerId(p.player)) {
        let binding = Binding {
            account: viewer.account,
            player: viewer.player,
            universe,
            epoch: Epoch(p.epoch),
        };
        match s
            .game
            .player_alliances(viewer, binding, vec![PlayerId(p.player)])
            .await
        {
            Ok(identities) => {
                display.war_with_viewer = identities
                    .get(&PlayerId(p.player))
                    .and_then(|a| a.war_with_viewer)
            }
            Err(ServiceError::NotFound | ServiceError::EpochChanged) => {}
            Err(err) => return Err(err.into()),
        }
    }
    if let Some(c) = &s.customization {
        let equipped = s
            .updates
            .equipped_insignias(universe, vec![PlayerId(p.player)])
            .await
            .map_err(ServiceError::from)?;
        if let Some((recipe, grants)) = equipped.get(&PlayerId(p.player)) {
            let mut catalog = c.catalog.clone();
            catalog.account_observation = display.account_cosmetics.clone();
            display.insignia = Some(c.appearance(effective_insignia(
                &catalog,
                recipe,
                c.policy,
                grants,
                display.evidence(),
                unbought_auth::now(),
            )));
        }
    }
    serde_json::to_value(display)
        .map(Some)
        .map_err(|_| ServiceError::InvariantFailure.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
    fn snapshot(subject: &str, tier: Option<u8>, at: i64) -> ProfileSnapshot {
        ProfileSnapshot {
            issuer: "issuer".into(),
            observed_at: at,
            profiles: vec![PublicProfile {
                subject: subject.into(),
                username: "player".into(),
                supporter_tier: tier,
                expires_at: at + 60,
            }],
        }
    }
    #[tokio::test]
    async fn reauthentication_invalidates_old_profiles_and_fences_in_flight_responses() {
        let cache = ProfileCache::default();
        let subjects = vec!["a".into()];
        cache
            .resolve(
                &subjects,
                || 100,
                |_| async { Ok(snapshot("a", None, 100)) },
            )
            .await;
        cache.invalidate("a");
        let updated = cache
            .resolve(
                &subjects,
                || 101,
                |_| async { Ok(snapshot("a", Some(3), 101)) },
            )
            .await;
        assert_eq!(
            updated["a"].profile.as_ref().unwrap().supporter_tier,
            Some(3)
        );
        cache.invalidate("a");
        let stale = cache
            .resolve(
                &subjects,
                || 102,
                |_| async {
                    cache.invalidate("a");
                    Ok(snapshot("a", Some(1), 100))
                },
            )
            .await;
        assert!(stale.is_empty());
    }
    #[tokio::test]
    async fn caches_batches_expires_and_clears_removed_tiers_and_omissions() {
        let cache = ProfileCache::default();
        let clock = AtomicI64::new(100);
        let calls = AtomicUsize::new(0);
        let subjects = vec!["a".into()];
        let now = || clock.load(Ordering::SeqCst);
        let first = cache
            .resolve(&subjects, now, |_| {
                calls.fetch_add(1, Ordering::SeqCst);
                async { Ok(snapshot("a", Some(3), 100)) }
            })
            .await;
        assert_eq!(first["a"].profile.as_ref().unwrap().supporter_tier, Some(3));
        cache
            .resolve(&subjects, now, |_| async {
                panic!("fresh cache must avoid network")
            })
            .await;
        clock.store(160, Ordering::SeqCst);
        let removed = cache
            .resolve(&subjects, now, |_| async { Ok(snapshot("a", None, 160)) })
            .await;
        assert_eq!(removed["a"].profile.as_ref().unwrap().supporter_tier, None);
        clock.store(220, Ordering::SeqCst);
        let omitted = cache
            .resolve(&subjects, now, |_| async {
                Ok(ProfileSnapshot {
                    issuer: "issuer".into(),
                    observed_at: 220,
                    profiles: vec![],
                })
            })
            .await;
        assert!(omitted["a"].profile.is_none());
        cache
            .resolve(&subjects, now, |_| async { panic!("negative cache") })
            .await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
    #[tokio::test]
    async fn failures_expiry_and_rate_limit_never_extend_a_badge() {
        let cache = ProfileCache::default();
        let subjects = vec!["a".into()];
        cache
            .resolve(
                &subjects,
                || 100,
                |_| async { Ok(snapshot("a", Some(1), 100)) },
            )
            .await;
        let mixed = vec!["a".into(), "b".into()];
        let kept = cache
            .resolve(
                &mixed,
                || 120,
                |_| async {
                    Err(ProfileError::RateLimited {
                        retry_after: std::time::Duration::from_secs(100),
                    })
                },
            )
            .await;
        assert_eq!(kept.len(), 1);
        assert!(
            cache
                .resolve(&mixed, || 160, |_| async { panic!("respect Retry-After") })
                .await
                .is_empty()
        );
        assert!(
            cache
                .resolve(&mixed, || 220, |_| async { Err(ProfileError::Unavailable) })
                .await
                .is_empty()
        );
    }
    #[tokio::test(start_paused = true)]
    async fn concurrent_wait_is_bounded_and_batches_are_bounded() {
        let cache = ProfileCache::default();
        let permit = cache.refresh.lock().await;
        assert!(
            cache
                .resolve(&["a".into()], || 100, |_| async { panic!("single flight") })
                .await
                .is_empty()
        );
        drop(permit);
        let subjects: Vec<_> = (0..205).map(|i| format!("s{i}")).collect();
        let calls = AtomicUsize::new(0);
        cache
            .resolve(
                &subjects,
                || 100,
                |batch| {
                    assert!(batch.len() <= 100);
                    calls.fetch_add(1, Ordering::SeqCst);
                    async {
                        Ok(ProfileSnapshot {
                            issuer: "issuer".into(),
                            observed_at: 100,
                            profiles: vec![],
                        })
                    }
                },
            )
            .await;
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }
}
