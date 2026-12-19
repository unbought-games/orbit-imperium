use super::*;

pub(super) async fn article_feedback(
    tx: &mut Tx<'_>,
    binding: Binding,
    clipping: Uuid,
) -> Result<(Option<ArticleVote>, Clipping), StoreError> {
    let (selected, article): (Option<sqlx::types::Json<ArticleVote>>, Value) = sqlx::query_as(
        "SELECT to_jsonb(v.vote), c.data->'article' FROM press_records c
         LEFT JOIN press_article_votes v ON v.clipping=c.id AND v.player=$4
         WHERE c.universe=$1 AND c.epoch=$2 AND c.id=$3 AND c.kind='Clipping'",
    )
    .bind(binding.universe.0)
    .bind(binding.epoch.0)
    .bind(clipping)
    .bind(binding.player.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    .ok_or(StoreError::NotFound)?;
    Ok((selected.map(|v| v.0), decode(article)?))
}

pub(super) async fn set_vote(
    tx: &mut Tx<'_>,
    b: Binding,
    at: i64,
    clipping: Uuid,
    vote: Option<ArticleVote>,
) -> Result<Uuid, StoreError> {
    let article = record(tx, b.universe, b.epoch, DeskKind::Clipping, clipping).await?;
    if let Some(vote) = vote {
        let direction = match vote {
            ArticleVote::Up => "Up",
            ArticleVote::Down => "Down",
        };
        sqlx::query(
            "INSERT INTO press_article_votes(universe, epoch, clipping, player, vote, at_ms)
             VALUES ($1,$2,$3,$4,$5,$6)
             ON CONFLICT (clipping, player) DO UPDATE SET vote=EXCLUDED.vote, at_ms=EXCLUDED.at_ms
             WHERE press_article_votes.vote IS DISTINCT FROM EXCLUDED.vote",
        )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(clipping)
        .bind(b.player.0)
        .bind(direction)
        .bind(at.max(article.at))
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    } else {
        sqlx::query("DELETE FROM press_article_votes WHERE clipping=$1 AND player=$2")
            .bind(clipping)
            .bind(b.player.0)
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
    }
    Ok(clipping)
}

pub(super) struct Letter {
    pub clipping: Uuid,
    pub body: String,
    pub anonymous: bool,
    pub passage: Option<String>,
    pub may_print: bool,
}

pub(super) async fn submit_letter(
    tx: &mut Tx<'_>,
    b: Binding,
    at: i64,
    letter: Letter,
) -> Result<Uuid, StoreError> {
    text(&letter.body, 4000)?;
    let clipping = record(tx, b.universe, b.epoch, DeskKind::Clipping, letter.clipping).await?;
    if let Some(passage) = &letter.passage {
        text(passage, 1000)?;
        let article = &clipping.data["article"];
        if !["headline", "dek", "body"].into_iter().any(|key| {
            article[key].as_str().is_some_and(|part| {
                let render = if key == "body" {
                    press_text
                } else {
                    press_inline_text
                };
                part.contains(passage) || render(part).contains(passage)
            })
        }) {
            return Err(StoreError::Conflict);
        }
    }
    let author = if letter.anonymous {
        None
    } else {
        Some(player_name(tx, b.universe, b.player).await?)
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO press_reader_letters(universe,epoch,clipping,body,passage,author_name,may_print,at_ms)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id",
    )
    .bind(b.universe.0).bind(b.epoch.0).bind(letter.clipping).bind(letter.body.trim())
    .bind(letter.passage).bind(author).bind(letter.may_print).bind(at.max(clipping.at))
    .fetch_one(&mut **tx).await.map_err(db_error)?;
    sqlx::query("INSERT INTO press_reader_letter_senders(letter,account,player) VALUES($1,$2,$3)")
        .bind(id)
        .bind(b.account.0)
        .bind(b.player.0)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(id)
}
