use super::*;
use crate::ordering::Tx;
use orbit_application::{Binding, ShipStoredVariant};
use reference::Source;
use sqlx::types::Json;
use std::collections::BTreeMap;
/// Verify the sender’s active rendition against its immutable server artifact.
async fn ship_art(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    p: Uuid,
    ship: &str,
) -> Result<Option<(Uuid, Uuid, i32)>, StoreError> {
    let row=sqlx::query("SELECT a.id,a.account,a.variants FROM universe_memberships m
        JOIN universes u ON u.id=m.universe AND u.epoch=$2
        JOIN empire_ship_equipment eq ON eq.universe=m.universe AND eq.account=m.account AND eq.target=$4
        JOIN ship_artifacts a ON a.id=eq.artwork AND a.account=eq.account
        JOIN ship_render_requests r ON r.id=a.request AND r.universe=u.id
            AND r.epoch=u.epoch AND r.account=m.account AND r.player=m.player AND r.target=eq.target
            AND r.stage='ready'
        WHERE m.universe=$1 AND m.player=$3 AND eq.design_id IS NOT NULL")
        .bind(u.0).bind(e.0).bind(p).bind(ship).fetch_optional(&mut **tx).await.map_err(db_error)?;
    let Some(row) = row else { return Ok(None) };
    let id: Uuid = row.try_get("id").map_err(db_error)?;
    let account: Uuid = row.try_get("account").map_err(db_error)?;
    let variants = row
        .try_get::<Json<Vec<ShipStoredVariant>>, _>("variants")
        .map_err(db_error)?
        .0;
    // Reconstruct the storage key from the same server identifiers used at render time.
    Ok(variants
        .iter()
        .enumerate()
        .filter_map(|(index, v)| {
            let key = format!("ship-appearances/{account}/{id}/{index}");
            (index < 1024
                && v.key == key
                && matches!(v.mime_type.as_str(), "image/webp" | "image/png")
                && (1..=4096).contains(&v.width)
                && (1..=4096).contains(&v.height))
            .then_some((v.width.abs_diff(640), v.mime_type != "image/webp", index))
        })
        .min()
        .map(|(_, _, index)| (account, id, index as i32)))
}

fn recipient_ships(
    player: orbit_application::PlayerId,
    payload: &Value,
) -> BTreeMap<(orbit_engine::ShipType, &str), u128> {
    let mut depicted = BTreeMap::new();
    match payload["kind"].as_str() {
        Some("Combat") => {
            for p in payload["participants"].as_array().into_iter().flatten() {
                let Some(side) = p["side"]
                    .as_str()
                    .filter(|s| matches!(*s, "Attacker" | "Defender"))
                else {
                    continue;
                };
                if p["owner"].as_str().and_then(|s| Uuid::parse_str(s).ok()) != Some(player.0) {
                    continue;
                }
                for (ship, count) in projection::per_ship(&p["units"]) {
                    *depicted.entry((ship, side)).or_insert(0u128) += count;
                }
            }
        }
        Some("ContactLost") => {
            for (ship, count) in projection::per_ship(&payload["own_lost_ships"]) {
                depicted.insert((ship, "ContactLost"), count);
            }
        }
        _ => {}
    }
    depicted
}

/// Called only after explicit opt-in on a signed submission. Identity matching
/// happens once, on the sender's own recipient projection in the submission tx.
pub(crate) async fn freeze_shared_liveries(
    tx: &mut Tx<'_>,
    b: Binding,
    source: Uuid,
    payload: &Value,
) -> Result<(), StoreError> {
    let depicted = recipient_ships(b.player, payload);
    for ((ship, role), count) in depicted {
        let target = format!("{ship:?}");
        if let Some((account, artifact, variant)) =
            ship_art(tx, b.universe, b.epoch, b.player.0, &target).await?
        {
            sqlx::query("INSERT INTO press_shared_ship_appearances(source,ship,role,quantity,source_account,artifact,variant)
                VALUES($1,$2,$3,$4::text::numeric,$5,$6,$7)")
                .bind(source).bind(target).bind(role).bind(count.to_string()).bind(account).bind(artifact).bind(variant)
                .execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    Ok(())
}

pub(super) async fn submitted_liveries(
    tx: &mut Tx<'_>,
    source: Uuid,
    name: &str,
) -> Result<Vec<PressArtReference>, StoreError> {
    let rows = sqlx::query(
        "SELECT ship,role,quantity::text AS quantity,source_account,artifact,variant
        FROM press_shared_ship_appearances WHERE source=$1 ORDER BY role,ship",
    )
    .bind(source)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    let mut refs = Vec::new();
    for row in rows {
        let target: &str = row.try_get("ship").map_err(db_error)?;
        let ship = serde_json::from_value::<orbit_engine::ShipType>(serde_json::json!(target))
            .map_err(|_| StoreError::CorruptData)?;
        let name_of_ship = projection::SHIPS
            .iter()
            .find(|(s, _, _)| *s == ship)
            .ok_or(StoreError::CorruptData)?
            .2;
        let role: &str = row.try_get("role").map_err(db_error)?;
        let count: &str = row.try_get("quantity").map_err(db_error)?;
        let account: Uuid = row.try_get("source_account").map_err(db_error)?;
        let artifact: Uuid = row.try_get("artifact").map_err(db_error)?;
        let index: i32 = row.try_get("variant").map_err(db_error)?;
        let role = match role {
            "Attacker" => "attacking",
            "Defender" => "defending",
            "ContactLost" => "reported lost",
            _ => return Err(StoreError::CorruptData),
        };
        refs.push(PressArtReference{
            label:format!("{name}’s {name_of_ship} livery"),
            provenance:format!("Shared by its owner with the signed report for {count} {role} {name_of_ship} ships. Appearance at submission"),
            source:Source::Object{key:format!("ship-appearances/{account}/{artifact}/{index}"),sha256:None,bytes:8*1024*1024},
        });
    }
    Ok(refs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_application::PlayerId;
    use orbit_engine::ShipType;
    use serde_json::json;
    #[test]
    fn consent_covers_only_the_submitters_depicted_ships_and_role() {
        let me = PlayerId(Uuid::new_v4());
        let other = PlayerId(Uuid::new_v4());
        let fighter = |owner, n, side| json!({"owner":owner,"side":side,"units":[{"item":{"kind":"Ship","id":"LightFighter"},"count":n}]});
        let report = json!({"kind":"Combat","participants":[fighter(me,"4","Attacker"),fighter(other,"27","Defender"),fighter(me,"2","Attacker")]});
        assert_eq!(
            recipient_ships(me, &report),
            BTreeMap::from([((ShipType::LightFighter, "Attacker"), 6)])
        );
        let lost =
            json!({"kind":"ContactLost","own_lost_ships":[{"ship_type":"Destroyer","count":"5"}]});
        assert_eq!(
            recipient_ships(me, &lost),
            BTreeMap::from([((ShipType::Destroyer, "ContactLost"), 5)])
        );
        let spy = json!({"kind":"Espionage","fleet":{"visibility":"Known","value":[{"ship_type":"Bomber","count":1200}]}});
        assert!(recipient_ships(me, &spy).is_empty());
    }
}
