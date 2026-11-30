use super::*;
use crate::ordering::Tx;
use orbit_application::{
    AllianceCrest, InsigniaCatalog, InsigniaRecipe, MediaReceipt, NEWSPAPER_ART,
};
use projection::{SHIPS, VisualEvidence, mentions};
use reference::Source;
use sqlx::types::Json;

fn atlas(label: String, provenance: &str, path: String) -> PressArtReference {
    PressArtReference {
        label,
        provenance: provenance.into(),
        source: Source::Atlas(path),
    }
}

async fn alliance_crest(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    id: Uuid,
    catalog: &InsigniaCatalog,
) -> Result<Option<(String, Source)>, StoreError> {
    let name: Option<String> =
        sqlx::query_scalar("SELECT name FROM alliances WHERE universe=$1 AND epoch=$2 AND id=$3")
            .bind(u.0)
            .bind(e.0)
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?;
    let Some(name) = name else { return Ok(None) };
    let public = crate::alliance_presentation::public(tx, id).await?;
    let source = match public.identity.crest {
        AllianceCrest::Composition { recipe } => {
            let grants: Vec<(String, String)> = sqlx::query_as(
                "SELECT DISTINCT kind,item_id FROM community_alliance_awards WHERE alliance=$1 AND universe=$2 AND epoch=$3",
            )
            .bind(id).bind(u.0).bind(e.0)
            .fetch_all(&mut **tx)
            .await
            .map_err(db_error)?;
            let recipe = if orbit_application::collective_recipe_access(catalog, &recipe, &grants) {
                recipe
            } else {
                InsigniaRecipe::default()
            };
            reference::emblem_source(catalog, &recipe)
        }
        AllianceCrest::Upload { media_id } => {
            let receipt:Option<Json<MediaReceipt>>=sqlx::query_scalar("SELECT receipt FROM alliance_media
                WHERE universe=$1 AND epoch=$2 AND alliance=$3 AND id=$4 AND state='ready' AND receipt IS NOT NULL")
                .bind(u.0).bind(e.0).bind(id).bind(media_id).fetch_optional(&mut **tx).await.map_err(db_error)?;
            receipt
                .filter(|r| {
                    r.bytes > 0
                        && r.bytes <= orbit_application::ALLIANCE_MEDIA_MAX_BYTES
                        && orbit_application::valid_asset_hash(&r.sha256)
                        && matches!(
                            r.content_type.as_str(),
                            "image/png" | "image/jpeg" | "image/webp" | "image/gif"
                        )
                })
                .map(|r| Source::Object {
                    key: format!("alliance-media/v1/{u}/{}/{id}/{media_id}/original", e.0),
                    sha256: Some(r.sha256.clone()),
                    bytes: r.bytes,
                })
        }
    };
    Ok(source.map(|s| (name, s)))
}

pub(super) async fn references(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    article: &Clipping,
    v: &VisualEvidence,
    cosmetics: &std::sync::Arc<PressArtCosmetics>,
) -> Result<Vec<PressArtReference>, StoreError> {
    let mut refs = Vec::new();

    let mentioned_ships = SHIPS
        .iter()
        .filter(|(_, _, name)| mentions(article, name) || mentions(article, &format!("{name}s")))
        .collect::<Vec<_>>();
    for (&player, name) in &v.players {
        if !mentions(article, name) {
            continue;
        }
        let row=sqlx::query("SELECT ei.recipe,i.issuer,i.subject,ARRAY(SELECT item_id FROM cosmetic_grants g WHERE g.account=m.account AND g.kind='insignia') AS grants
             FROM universe_memberships m JOIN universes u ON u.id=m.universe AND u.epoch=$2
             LEFT JOIN oidc_identity i ON i.account=m.account
             JOIN empire_insignias ei ON ei.universe=m.universe AND ei.account=m.account
             WHERE m.universe=$1 AND m.player=$3 AND ei.recipe IS NOT NULL")
            .bind(u.0).bind(e.0).bind(player).fetch_optional(&mut **tx).await.map_err(db_error)?;
        if let Some(row) = row {
            let recipe = row
                .try_get::<Json<InsigniaRecipe>, _>("recipe")
                .map_err(db_error)?
                .0;
            let grants: Vec<String> = row.try_get("grants").map_err(db_error)?;
            let identity = orbit_application::PlayerIdentity {
                issuer: row.try_get("issuer").map_err(db_error)?,
                subject: row.try_get("subject").map_err(db_error)?,
                player: orbit_application::PlayerId(player),
                username: name.clone(),
                // The cosmetic resolver consumes only issuer/subject; classification is not disclosed.
                kind: orbit_application::PlayerKind::Human,
            };
            refs.push(PressArtReference {
                label: format!("{name}’s insignia"),
                provenance: "Public empire identity at illustration time".into(),
                source: Source::PlayerEmblem {
                    identity: std::sync::Arc::new(identity),
                    cosmetics: cosmetics.clone(),
                    recipe,
                    grants,
                },
            });
        }
    }
    for (&id, names) in &v.alliances {
        if names.iter().any(|name| mentions(article, name))
            && let Some((name, source)) = alliance_crest(tx, u, e, id, &cosmetics.catalog).await?
        {
            refs.push(PressArtReference {
                label: format!("{name} crest"),
                provenance: "Public alliance identity at illustration time".into(),
                source,
            });
        }
    }
    for (id, b) in &v.bodies {
        let key = if b.moon {
            let hash = id.to_string().bytes().fold(2166136261u32, |h, c| {
                (h ^ u32::from(c)).wrapping_mul(16777619)
            });
            format!("moon-{:02}", 1 + hash % 3)
        } else {
            // New lookups freeze the art slot. For older observations, a current skin
            // belongs only to the cited body ID, never a later occupant at its coordinates.
            let slot = if b.art_slot.is_none() && !b.removed {
                sqlx::query_scalar::<_,i16>("SELECT a.art_slot FROM body_appearances a JOIN bodies b ON b.id=a.body JOIN universes u ON u.id=b.universe WHERE b.id=$1 AND u.id=$2 AND u.epoch=$3 AND b.kind='Planet'")
                    .bind(id).bind(u.0).bind(e.0).fetch_optional(&mut **tx).await.map_err(db_error)?.and_then(|n|u64::try_from(n).ok())
            } else {
                b.art_slot
            };
            let slot = slot.unwrap_or(u64::from(b.position));
            format!(
                "planet-{:02}",
                if (1..=15).contains(&slot) { slot } else { 4 }
            )
        };
        refs.push(atlas(
            b.name.clone(),
            "Galaxy body appearance",
            format!("art/atlas/{key}-640.webp"),
        ));
    }
    for size in &v.debris {
        refs.push(atlas(
            format!("{size} debris field"),
            "Observed resource scale",
            format!("art/debris/debris-{size}.webp"),
        ));
    }
    for &(ship, slug, name) in SHIPS {
        if v.ships.contains(&ship)
            || (!v.redacted_fleet && mentioned_ships.iter().any(|(s, _, _)| *s == ship))
        {
            refs.push(atlas(
                name.into(),
                if v.ships.contains(&ship) {
                    "Cited game evidence, standard hull"
                } else {
                    "Depicted class, standard hull"
                },
                format!("art/atlas/objects/{slug}-640.webp"),
            ));
        }
    }
    if refs.is_empty()
        && let Some(plate) = article.image.as_ref()
        && let Some(path) = NEWSPAPER_ART.iter().find(|p| **p == plate.src)
    {
        refs.push(atlas(
            "Published archive plate".into(),
            "Printed article illustration",
            path.trim_start_matches('/').into(),
        ));
    }
    Ok(refs)
}
