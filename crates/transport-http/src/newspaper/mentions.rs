use super::*;

/// Resolve artwork in one batch after the archive has established visibility.
/// Never send the reader current names, grants or private account identifiers.
pub(super) async fn decorate<S: IdentityStore>(
    s: &HttpState<S>,
    universe: UniverseId,
    mentions: &mut [PressMention],
) {
    let Some(c) = &s.customization else { return };
    if mentions.is_empty() {
        return;
    }
    let players = mentions.iter().map(|m| m.player).collect();
    let Ok(equipped) = s.updates.equipped_insignias(universe, players).await else {
        return;
    };
    if equipped.is_empty() {
        return;
    }
    let mut displays = std::collections::BTreeMap::new();
    if let Some(profiles) = &s.profiles
        && let Ok(identities) = s
            .updates
            .player_identities(universe, equipped.keys().copied().collect())
            .await
    {
        displays.extend(
            profiles
                .display(identities)
                .await
                .into_iter()
                .map(|d| (d.player, d)),
        );
    }
    for mention in mentions {
        let Some((recipe, grants)) = equipped.get(&mention.player) else {
            continue;
        };
        let display = displays.get(&mention.player);
        let mut catalog = c.catalog.clone();
        catalog.account_observation = display.and_then(|d| d.account_cosmetics.clone());
        let effective = effective_insignia(
            &catalog,
            recipe,
            c.policy,
            grants,
            display.map(|d| d.evidence()).unwrap_or_default(),
            unbought_auth::now(),
        );
        mention.insignia = serde_json::to_value(c.appearance(effective)).ok();
    }
}
