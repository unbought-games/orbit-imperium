use super::*;
use sqlx::postgres::PgRow;

pub(super) struct Credit {
    pub staff: Option<Uuid>,
    pub house: Option<Uuid>,
}
pub(super) async fn resolve_credit(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    at: i64,
    a: &ArticleDraft,
) -> Result<Credit, StoreError> {
    let house = match a.byline.as_str() {
        "The Census Desk" => "census",
        "Office of the Editor" => "editorial",
        _ => "archive",
    };
    if let Some(staff) = a.author_id {
        let matches:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM press_staff WHERE universe=$1 AND epoch=$2 AND id=$3 AND byline=$4)")
            .bind(u.0).bind(e.0).bind(staff).bind(&a.byline).fetch_one(&mut **tx).await.map_err(db_error)?;
        if !matches {
            return Err(StoreError::Conflict);
        }
        return Ok(Credit {
            staff: Some(staff),
            house: None,
        });
    }
    // Trusted direct publication (outside a worker turn) can resolve a unique
    // named reporter. A reused name alone cannot authorize a personal credit.
    if house == "archive" {
        let matches:Vec<Uuid>=sqlx::query_scalar("SELECT id FROM press_staff WHERE universe=$1 AND epoch=$2 AND byline=$3 AND hired_at<=$4 LIMIT 2")
            .bind(u.0).bind(e.0).bind(&a.byline).bind(at).fetch_all(&mut **tx).await.map_err(db_error)?;
        match matches.as_slice() {
            [staff] => {
                return Ok(Credit {
                    staff: Some(*staff),
                    house: None,
                });
            }
            [] => {}
            _ => return Err(StoreError::Conflict),
        }
    }
    let id=sqlx::query_scalar("INSERT INTO press_house_bylines(universe,epoch,byline,desk,first_at)
        VALUES($1,$2,$3,$4,$5) ON CONFLICT(universe,epoch,byline) DO UPDATE SET first_at=least(press_house_bylines.first_at,excluded.first_at) RETURNING id")
        .bind(u.0).bind(e.0).bind(&a.byline).bind(house).bind(at).fetch_one(&mut **tx).await.map_err(db_error)?;
    Ok(Credit {
        staff: None,
        house: Some(id),
    })
}
pub(super) async fn enrich<'a>(
    db: impl sqlx::Executor<'a, Database = sqlx::Postgres>,
    u: UniverseId,
    articles: &mut [Clipping],
) -> Result<(), StoreError> {
    let ids: Vec<_> = articles
        .iter()
        .filter(|a| a.author_id.is_none())
        .map(|a| a.id)
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    let rows: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT id,COALESCE(credited_staff,credited_house) FROM press_records
        WHERE universe=$1 AND kind='Clipping' AND id=ANY($2)",
    )
    .bind(u.0)
    .bind(ids)
    .fetch_all(db)
    .await
    .map_err(db_error)?;
    let map: std::collections::HashMap<_, _> = rows.into_iter().collect();
    for a in articles.iter_mut().filter(|a| a.author_id.is_none()) {
        a.author_id = map.get(&a.id).copied().flatten();
    }
    Ok(())
}

fn biography(desk: &str, byline: &str) -> &'static str {
    match (desk, byline) {
        ("editor", "M. Vell") => {
            "M. Vell edits the Record and signs off on its front page. Decisions about assignments, corrections and changes to the masthead cross Vell’s desk."
        }
        ("salvage", "Vera Wake") => {
            "Vera Wake covers the salvage trade. She follows debris fields from the first signal to the last recycler, with a particular interest in who arrived early."
        }
        ("community", "Pip Bell") => {
            "Pip Bell writes about life between fleet launches. The classifieds, the smaller colonies and the people who keep showing up for one another are regular stops on her beat."
        }
        ("diplomacy", "Cass Vey") => {
            "Cass Vey follows alliance diplomacy. She collects the rival accounts of a negotiation and asks which parts both sides are willing to put on the record."
        }
        ("editor", _) => "Edits the Record and oversees the paper’s coverage and corrections.",
        ("salvage", _) => {
            "Covers fleet encounters, the salvage trade and the people who clear the debris fields."
        }
        ("community", _) => {
            "Reports on the players, trades and local arrangements that hold the universe together."
        }
        ("diplomacy", _) => {
            "Covers alliance politics, negotiations and the public aftermath of disputes."
        }
        ("census", _) => {
            "The Census Desk takes stock of the universe at noon, counting players, alliances and inhabited worlds from the public galaxy register."
        }
        ("editorial", _) => {
            "The Office of the Editor publishes formal notices about the Record, including changes to its staff."
        }
        _ => {
            "This byline appears in the newspaper archive. The original edition supplies the spelling and the credit."
        }
    }
}
fn row_author(r: PgRow) -> PressAuthor {
    let byline: String = r.get("byline");
    let desk: String = r.get("desk");
    let bio = r
        .get::<Option<String>, _>("public_bio")
        .unwrap_or_else(|| biography(&desk, &byline).to_string());
    let link = |id: &str, name: &str| {
        r.get::<Option<Uuid>, _>(id).map(|id| AuthorLink {
            id,
            byline: r.get(name),
        })
    };
    PressAuthor {
        id: r.get("id"),
        byline,
        desk,
        bio,
        kind: r.get("kind"),
        hired_at: r.get("hired_at"),
        dismissed_at: r.get("dismissed_at"),
        dismissal_reason: r.get("public_reason"),
        personnel_clipping: r.get("clipping"),
        predecessor: link("previous_id", "previous_name"),
        successor: link("next_id", "next_name"),
        article_count: r.get("article_count"),
    }
}
async fn load_authors(
    tx: &mut Tx<'_>,
    u: UniverseId,
    id: Option<Uuid>,
    cursor: Option<(i64, Uuid)>,
    limit: i64,
) -> Result<Vec<PressAuthor>, StoreError> {
    let rows = sqlx::query(include_str!("authors.sql"))
        .bind(u.0)
        .bind(id)
        .bind(cursor.map(|c| c.0))
        .bind(cursor.map(|c| c.1))
        .bind(limit)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(rows.into_iter().map(row_author).collect())
}
fn next_before<T>(rows: &mut Vec<T>, limit: u32, id: impl Fn(&T) -> Uuid) -> Option<Uuid> {
    if rows.len() <= limit as usize {
        return None;
    }
    rows.truncate(limit as usize);
    rows.last().map(id)
}
fn page_size(limit: u32) -> Result<i64, StoreError> {
    if !(1..=100).contains(&limit) {
        return Err(StoreError::InvalidCursor);
    }
    Ok(i64::from(limit) + 1)
}
pub(super) async fn directory(
    store: &PgStore,
    u: UniverseId,
    before: Option<Uuid>,
    limit: u32,
) -> Result<AuthorDirectory, StoreError> {
    let size = page_size(limit)?;
    let mut tx = crate::snapshots::begin(store, store.read_pool()?).await?;
    sqlx::query("SELECT id FROM universes WHERE id=$1")
        .bind(u.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
    let cursor = match before {
        Some(id) => {
            let at = sqlx::query_scalar(
                "SELECT listed_at FROM press_public_bylines WHERE universe=$1 AND id=$2",
            )
            .bind(u.0)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::InvalidCursor)?;
            Some((at, id))
        }
        None => None,
    };
    let mut authors = load_authors(&mut tx, u, None, cursor, size).await?;
    let next_before = next_before(&mut authors, limit, |a| a.id);
    Ok(AuthorDirectory {
        authors,
        next_before,
    })
}
pub(super) async fn profile(
    store: &PgStore,
    u: UniverseId,
    id: Uuid,
    before: Option<Uuid>,
    limit: u32,
) -> Result<AuthorProfile, StoreError> {
    let size = page_size(limit)?;
    let mut tx = crate::snapshots::begin(store, store.read_pool()?).await?;
    let author = load_authors(&mut tx, u, Some(id), None, 1)
        .await?
        .pop()
        .ok_or(StoreError::NotFound)?;
    let cutoff: Option<i64> = match before {
        Some(clip) => Some(
            sqlx::query_scalar(
                "SELECT at_ms FROM press_records WHERE universe=$1 AND kind='Clipping'
            AND COALESCE(credited_staff,credited_house)=$2 AND id=$3",
            )
            .bind(u.0)
            .bind(id)
            .bind(clip)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::InvalidCursor)?,
        ),
        None => None,
    };
    let rows=sqlx::query("SELECT id,at_ms,(data #>> '{article,edition}')::uuid AS edition,data #>> '{article,section}' AS section,
        data #>> '{article,headline}' AS headline,data #>> '{article,dek}' AS dek,(data #>> '{article,corrects}')::uuid AS corrects
        FROM press_records WHERE universe=$1 AND kind='Clipping' AND COALESCE(credited_staff,credited_house)=$2
        AND ($3::bigint IS NULL OR (at_ms,id)<($3,$4::uuid)) ORDER BY at_ms DESC,id DESC LIMIT $5")
        .bind(u.0).bind(id).bind(cutoff).bind(before).bind(size).fetch_all(&mut *tx).await.map_err(db_error)?;
    let mut articles: Vec<_> = rows
        .into_iter()
        .map(|r| AuthorArticle {
            id: r.get("id"),
            edition: r.get("edition"),
            published_at: r.get("at_ms"),
            headline: r.get("headline"),
            section: r.get("section"),
            dek: r.get("dek"),
            corrects: r.get("corrects"),
        })
        .collect();
    let next_before = next_before(&mut articles, limit, |a| a.id);
    Ok(AuthorProfile {
        author,
        articles,
        next_before,
    })
}
