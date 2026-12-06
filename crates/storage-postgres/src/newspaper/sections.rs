use super::*;

pub(super) async fn articles(
    store: &PgStore,
    universe: UniverseId,
    section: &str,
    before: Option<Uuid>,
    limit: u32,
) -> Result<SectionArticlePage, StoreError> {
    let section = section.trim();
    if !orbit_application::readable_public_text(section) || !(1..=100).contains(&limit) {
        return Err(StoreError::InvalidCursor);
    }
    let mut tx = crate::snapshots::begin(store, store.read_pool()?).await?;
    sqlx::query("SELECT id FROM universes WHERE id=$1")
        .bind(universe.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
    let cutoff: Option<i64> = match before {
        Some(cursor) => Some(
            sqlx::query_scalar(
                "SELECT published_at FROM press_section_articles
                 WHERE universe=$1 AND press_section_key(section)=press_section_key($2) AND id=$3",
            )
            .bind(universe.0)
            .bind(section)
            .bind(cursor)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::InvalidCursor)?,
        ),
        None => None,
    };
    let rows = sqlx::query(
        "SELECT id, edition, edition_number, published_at, headline, byline, section
         FROM press_section_articles
         WHERE universe=$1 AND md5(press_section_key(section))=md5(press_section_key($2))
           AND press_section_key(section)=press_section_key($2)
           AND ($3::bigint IS NULL OR (published_at,id)<($3,$4::uuid))
         ORDER BY published_at DESC,id DESC LIMIT $5",
    )
    .bind(universe.0)
    .bind(section)
    .bind(cutoff)
    .bind(before)
    .bind(i64::from(limit) + 1)
    .fetch_all(&mut *tx)
    .await
    .map_err(db_error)?;
    let more = rows.len() > limit as usize;
    let items: Vec<_> = rows
        .into_iter()
        .take(limit as usize)
        .map(|r| SectionArticle {
            id: r.get("id"),
            edition: r.get("edition"),
            edition_number: r.get("edition_number"),
            published_at: r.get("published_at"),
            headline: r.get("headline"),
            byline: r.get("byline"),
            section: r.get("section"),
        })
        .collect();
    let next_before = items.last().filter(|_| more).map(|item| item.id);
    Ok(SectionArticlePage { items, next_before })
}
