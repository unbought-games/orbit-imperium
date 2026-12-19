use super::*;

impl PgStore {
    pub(crate) async fn read_press(&self, q: PressQueryRequest) -> Result<PressView, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        let b = q.context.binding;
        crate::binding::check_read(&mut tx, b).await?;
        let at = now(&mut tx).await?;
        let closes_at = next_closes_at(&mut tx, b, at).await?;
        let unread = press_unread(&mut tx, b).await?;
        let mut view = PressView {
            closes_at,
            unread,
            ..Default::default()
        };
        match q.query {
            PressQuery::ArticleFeedback { clipping } => {
                let (vote, article) = feedback::article_feedback(&mut tx, b, clipping).await?;
                view.vote = vote;
                view.mentions = mentions(&mut *tx, b.universe, &article, false).await?;
                view.can_message_author = Some(
                    correspondence::active_author(&mut tx, b, clipping, at)
                        .await?
                        .is_some(),
                );
            }
            PressQuery::Desk {} => {
                view.placement = player::placement(&mut tx, b, closes_at).await?;
            }
            PressQuery::Inbox { before } => {
                let (notices, next_before) = inbox(&mut tx, b, before, 25, false, false).await?;
                view.notices = notices;
                view.next_before = next_before;
            }
            PressQuery::PreviewReport { report, anonymous } => {
                view.attachment = Some(player::attachment(&mut tx, b, report, anonymous).await?);
            }
        }
        tx.commit().await.map_err(db_error)?;
        Ok(view)
    }

    pub(crate) async fn read_public_press(
        &self,
        u: UniverseId,
        q: PublicPressQuery,
    ) -> Result<PublicPressView, StoreError> {
        if !self.newspaper_enabled {
            return Err(StoreError::NotFound);
        }
        let pool = self.read_pool()?;
        match q {
            PublicPressQuery::SectionArticles {
                section,
                before,
                limit,
            } => Ok(PublicPressView::SectionArticles(
                sections::articles(self, u, &section, before, limit).await?,
            )),
            PublicPressQuery::Authors { before, limit } => Ok(PublicPressView::Authors(
                authors::directory(self, u, before, limit).await?,
            )),
            PublicPressQuery::Author { id, before, limit } => Ok(PublicPressView::Author(
                authors::profile(self, u, id, before, limit).await?,
            )),
            PublicPressQuery::Editions { before, limit } => {
                if !(1..=50).contains(&limit) || before.is_some_and(|n| n <= 0) {
                    return Err(StoreError::InvalidCursor);
                }
                let rows=sqlx::query("SELECT e.id,e.number,e.closes_at,e.edition->>'masthead' AS masthead,e.edition->>'headline' AS headline,coalesce(p.rehearsal,false) AS rehearsal FROM press_editions e LEFT JOIN press_production p ON NOT p.superseded AND (p.universe,p.epoch,p.deadline)=(e.universe,e.epoch,e.closes_at) JOIN universes u ON u.id=e.universe AND u.epoch=e.epoch WHERE u.id=$1 AND ($2::bigint IS NULL OR number<$2) ORDER BY number DESC LIMIT $3")
                    .bind(u.0).bind(before).bind(i64::from(limit)+1).fetch_all(pool).await.map_err(db_error)?;
                let more = rows.len() > limit as usize;
                let editions: Vec<_> = rows
                    .into_iter()
                    .take(limit as usize)
                    .map(|r| EditionSummary {
                        id: r.get("id"),
                        number: r.get("number"),
                        rehearsal: r.get("rehearsal"),
                        published_at: r.get("closes_at"),
                        masthead: r.get("masthead"),
                        headline: r.get("headline"),
                    })
                    .collect();
                let next_before = editions.last().filter(|_| more).map(|e| e.number);
                Ok(PublicPressView::Editions(EditionPage {
                    editions,
                    next_before,
                }))
            }
            PublicPressQuery::Edition(id) => {
                let v: Value = sqlx::query_scalar(
                    "SELECT CASE WHEN p.rehearsal THEN e.edition || '{\"rehearsal\":true}'::jsonb ELSE e.edition END
                      FROM press_editions e LEFT JOIN press_production p ON NOT p.superseded AND (p.universe,p.epoch,p.deadline)=(e.universe,e.epoch,e.closes_at)
                      WHERE e.universe=$1 AND e.id=$2",
                )
                .bind(u.0)
                .bind(id)
                .fetch_optional(pool)
                .await
                .map_err(db_error)?
                .ok_or(StoreError::NotFound)?;
                let mut edition: PrintedEdition = decode(v)?;
                authors::enrich(pool, u, &mut edition.articles).await?;
                Ok(PublicPressView::Edition(edition))
            }
            PublicPressQuery::Corrections(id) => {
                // Only publication creates Clipping records. Resolve the original even
                // when no correction exists so unknown or cross-universe IDs get a 404.
                let items: Value = sqlx::query_scalar(
                    "SELECT COALESCE(jsonb_agg(jsonb_build_object(
                         'id', c.id, 'headline', c.data #>> '{article,headline}')
                         ORDER BY c.at_ms DESC, c.id) FILTER (WHERE c.id IS NOT NULL), '[]'::jsonb)
                     FROM press_records AS original
                     LEFT JOIN press_records AS c
                       ON c.universe=original.universe AND c.epoch=original.epoch
                      AND c.kind='Clipping' AND c.data #>> '{article,corrects}'=original.id::text
                     WHERE original.universe=$1 AND original.id=$2 AND original.kind='Clipping'
                     GROUP BY original.id",
                )
                .bind(u.0)
                .bind(id)
                .fetch_optional(pool)
                .await
                .map_err(db_error)?
                .ok_or(StoreError::NotFound)?;
                Ok(PublicPressView::Corrections(decode(items)?))
            }
            PublicPressQuery::Clipping(id) => {
                let v:Value=sqlx::query_scalar("SELECT data->'article' FROM press_records WHERE universe=$1 AND id=$2 AND kind='Clipping'")
                    .bind(u.0).bind(id).fetch_optional(pool).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
                let mut article: Clipping = decode(v)?;
                article.mentions = mentions(pool, u, &article, true).await?;
                authors::enrich(pool, u, std::slice::from_mut(&mut article)).await?;
                Ok(PublicPressView::Clipping(article))
            }
        }
    }
}
pub(crate) async fn mark_notice_read(
    tx: &mut Tx<'_>,
    b: Binding,
    notice: Uuid,
    at: i64,
) -> Result<(), StoreError> {
    let result=sqlx::query("UPDATE press_notices SET read_at=COALESCE(read_at,GREATEST(at_ms,$5)) WHERE universe=$1 AND epoch=$2 AND player=$3 AND id=$4")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(notice).bind(at).execute(&mut **tx).await.map_err(db_error)?;
    if result.rows_affected() != 1 {
        return Err(StoreError::NotFound);
    }
    Ok(())
}
pub(crate) async fn press_unread(tx: &mut Tx<'_>, b: Binding) -> Result<i64, StoreError> {
    sqlx::query_scalar("SELECT count(*) FROM press_notices WHERE universe=$1 AND epoch=$2 AND player=$3 AND read_at IS NULL AND archived_at IS NULL")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).fetch_one(&mut **tx).await.map_err(db_error)
}
pub(crate) async fn social_press_page(
    tx: &mut Tx<'_>,
    b: Binding,
    cursor: Option<Uuid>,
    limit: u32,
    archived: bool,
    unread_only: bool,
) -> Result<(Vec<PressNotice>, Option<Uuid>), StoreError> {
    let before=match cursor{
        Some(id)=>Some(sqlx::query_scalar("SELECT sequence FROM press_notices WHERE universe=$1 AND epoch=$2 AND player=$3 AND id=$4")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(id).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::InvalidCursor)?),
        None=>None,
    };
    let (rows, next) = inbox(tx, b, before, limit, archived, unread_only).await?;
    let next_id = rows.last().filter(|_| next.is_some()).map(|n| n.id);
    Ok((rows, next_id))
}
async fn inbox(
    tx: &mut Tx<'_>,
    b: Binding,
    before: Option<i64>,
    limit: u32,
    archived: bool,
    unread_only: bool,
) -> Result<(Vec<PressNotice>, Option<i64>), StoreError> {
    if before.is_some_and(|x| x <= 0) {
        return Err(StoreError::InvalidCursor);
    }
    let rows = sqlx::query(include_str!("inbox.sql"))
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .bind(before)
        .bind(archived)
        .bind(unread_only)
        .bind(i64::from(limit) + 1)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?;
    let more = rows.len() > limit as usize;
    let notices = rows
        .into_iter()
        .take(limit as usize)
        .map(|r| {
            Ok(PressNotice {
                id: r.get("id"),
                sequence: r.get("sequence"),
                created_at: r.get("at_ms"),
                read: r.get("read"),
                content: decode(r.get("content"))?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    let next_before = notices.last().filter(|_| more).map(|n| n.sequence);
    Ok((notices, next_before))
}

// Resolve at publication, before filtering visibility. A private namesake must
// not make an otherwise ambiguous reference appear unique to a public reader.
async fn mentions<'a>(
    connection: impl sqlx::Executor<'a, Database = sqlx::Postgres>,
    universe: UniverseId,
    article: &Clipping,
    public_only: bool,
) -> Result<Vec<PressMention>, StoreError> {
    let names: Vec<_> = press_names(article).into_iter().collect();
    if names.is_empty() {
        return Ok(vec![]);
    }
    // Old rehearsals have no observed print time. Leave their names plain
    // rather than interpreting a simulated deadline as historical evidence.
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "WITH clipping AS (
            SELECT c.epoch, coalesce((c.data->>'name_cutoff')::bigint,
                CASE WHEN NOT EXISTS (
                    SELECT 1 FROM press_production p WHERE p.rehearsal AND NOT p.superseded
                    AND (p.universe,p.epoch,p.deadline)=(c.universe,c.epoch,c.at_ms)
                ) THEN c.at_ms END) AS cutoff
            FROM press_records c WHERE c.universe=$1 AND c.id=$2 AND c.kind='Clipping'
        ), candidates AS (
            SELECT n.name, e.player, e.public, e.removed, count(*) OVER (PARTITION BY n.name) AS matches
            FROM clipping c JOIN empire_profiles e ON e.universe=$1 AND e.epoch=c.epoch
            JOIN orbit_profiles o ON o.id=e.profile
            CROSS JOIN LATERAL (
                SELECT name FROM orbit_name_history WHERE account=o.account AND observed_at <= c.cutoff
                ORDER BY observed_at DESC LIMIT 1
            ) n
            WHERE e.joined_at <= c.cutoff AND n.name=ANY($3)
        )
        SELECT name, player FROM candidates
        WHERE matches=1 AND NOT removed AND (public OR NOT $4)
        ORDER BY name LIMIT 50"
    ).bind(universe.0).bind(article.id).bind(names).bind(public_only)
        .fetch_all(connection).await.map_err(db_error)?;
    Ok(rows
        .into_iter()
        .map(|(name, id)| PressMention {
            name,
            player: PlayerId(id),
            insignia: None,
        })
        .collect())
}
