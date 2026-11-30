use super::*;

impl PgStore {
    pub(crate) async fn read_press(&self, q: PressQueryRequest) -> Result<PressView, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        let b = q.context.binding;
        crate::binding::check_read(&mut tx, b).await?;
        let at = now(&mut tx).await?;
        let closes_at = next_closes_at(&mut tx, b, at).await?;
        let unread=sqlx::query_scalar("SELECT count(*) FROM press_notices WHERE universe=$1 AND epoch=$2 AND player=$3 AND read_at IS NULL").bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).fetch_one(&mut *tx).await.map_err(db_error)?;
        let mut view = PressView {
            closes_at,
            unread,
            ..Default::default()
        };
        match q.query {
            PressQuery::Desk {} => {
                view.placement = player::placement(&mut tx, b, closes_at).await?;
            }
            PressQuery::Inbox { before } => {
                let (notices, next_before) = inbox(&mut tx, b, before).await?;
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
        let pool = self.read_pool()?;
        match q {
            PublicPressQuery::Editions { before, limit } => {
                if !(1..=50).contains(&limit) || before.is_some_and(|n| n <= 0) {
                    return Err(StoreError::InvalidCursor);
                }
                let rows=sqlx::query("SELECT e.id,e.number,e.closes_at,e.edition->>'masthead' AS masthead,e.edition->>'headline' AS headline FROM press_editions e JOIN universes u ON u.id=e.universe AND u.epoch=e.epoch WHERE u.id=$1 AND ($2::bigint IS NULL OR number<$2) ORDER BY number DESC LIMIT $3")
                    .bind(u.0).bind(before).bind(i64::from(limit)+1).fetch_all(pool).await.map_err(db_error)?;
                let more = rows.len() > limit as usize;
                let editions: Vec<_> = rows
                    .into_iter()
                    .take(limit as usize)
                    .map(|r| EditionSummary {
                        id: r.get("id"),
                        number: r.get("number"),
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
                    "SELECT edition FROM press_editions WHERE universe=$1 AND id=$2",
                )
                .bind(u.0)
                .bind(id)
                .fetch_optional(pool)
                .await
                .map_err(db_error)?
                .ok_or(StoreError::NotFound)?;
                Ok(PublicPressView::Edition(decode(v)?))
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
                Ok(PublicPressView::Clipping(decode(v)?))
            }
        }
    }
}
async fn inbox(
    tx: &mut Tx<'_>,
    b: Binding,
    before: Option<i64>,
) -> Result<(Vec<PressNotice>, Option<i64>), StoreError> {
    if before.is_some_and(|x| x <= 0) {
        return Err(StoreError::InvalidCursor);
    }
    let rows=sqlx::query("SELECT n.id,n.sequence,n.at_ms,n.read_at IS NOT NULL AS read,
        CASE n.kind WHEN 'Edition' THEN jsonb_build_object('type','Edition','edition',n.subject,'headline',e.edition->'headline')
        WHEN 'Clipping' THEN jsonb_build_object('type','Clipping','clipping',n.subject,'edition',r.data->'article'->'edition','headline',r.data->'article'->'headline')
        WHEN 'Interview' THEN jsonb_build_object('type','Interview','interview',n.subject,'byline',r.data->'byline','question',r.data->'question','deadline',r.data->'deadline','replies',COALESCE((SELECT jsonb_agg(jsonb_build_object('id',s.id,'sent_at',s.at_ms,'body',s.data->'body') ORDER BY s.at_ms,s.id) FROM press_records s WHERE s.universe=n.universe AND s.epoch=n.epoch AND s.kind='Reply' AND s.data->>'interview'=n.subject::text),'[]'::jsonb)) END AS content
        FROM press_notices n LEFT JOIN press_editions e ON n.kind='Edition' AND e.id=n.subject LEFT JOIN press_records r ON n.kind<>'Edition' AND r.id=n.subject
        WHERE n.universe=$1 AND n.epoch=$2 AND n.player=$3 AND ($4::bigint IS NULL OR n.sequence<$4) ORDER BY n.sequence DESC LIMIT 26")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(before).fetch_all(&mut **tx).await.map_err(db_error)?;
    let more = rows.len() > 25;
    let notices = rows
        .into_iter()
        .take(25)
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
