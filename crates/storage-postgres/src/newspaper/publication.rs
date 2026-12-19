use super::*;
use std::collections::BTreeSet;

impl PgStore {
    /// The worker owns deadline scheduling, including the explicit local development clock.
    /// A retry returns the edition already in print, even after the newsroom changes.
    pub async fn publish_press_edition(
        &self,
        u: UniverseId,
        e: Epoch,
        closes_at: i64,
        draft: EditionDraft,
    ) -> Result<PrintedEdition, StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let (edition, _) = print_edition(&mut tx, u, e, closes_at, draft).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(edition)
    }
}
pub(crate) async fn print_edition(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    closes_at: i64,
    draft: EditionDraft,
) -> Result<(PrintedEdition, bool), StoreError> {
    scope(tx, u, e).await?;
    let existing: Option<Value> = sqlx::query_scalar(
        "SELECT edition FROM press_editions WHERE universe=$1 AND epoch=$2 AND closes_at=$3",
    )
    .bind(u.0)
    .bind(e.0)
    .bind(closes_at)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    if let Some(v) = existing {
        let mut edition: PrintedEdition = decode(v)?;
        authors::enrich(&mut **tx, u, &mut edition.articles).await?;
        return Ok((edition, false));
    }
    if closes_at < 0 || closes_at % PRESS_DAY_MS != PRESS_DAY_MS / 2 || draft.articles.is_empty() {
        return Err(StoreError::Conflict);
    }
    if !orbit_application::readable_public_text(&draft.masthead) {
        return Err(StoreError::Conflict);
    }
    for f in &draft.figures {
        if !orbit_application::readable_public_text(&f.label)
            || !orbit_application::readable_public_text(&f.value)
        {
            return Err(StoreError::Conflict);
        }
    }
    let (number,last):(i64,Option<i64>)=sqlx::query_as("SELECT COALESCE(max(number),0)+1,max(closes_at) FROM press_editions WHERE universe=$1 AND epoch=$2")
            .bind(u.0).bind(e.0).fetch_one(&mut **tx).await.map_err(db_error)?;
    if last.is_some_and(|boundary| boundary >= closes_at) {
        return Err(StoreError::Conflict);
    }
    let id = Uuid::new_v4();
    let mut articles = Vec::new();
    for a in draft.articles {
        let clip = print_article(tx, u, e, id, closes_at, a).await?;
        articles.push(clip);
    }
    if let Some(notice) = print_war_declarations(tx, u, e, id, closes_at).await? {
        articles.push(notice);
    }
    let ad_values:Vec<Value>=sqlx::query_scalar("SELECT r.data FROM press_placements p JOIN press_records r ON r.id=p.source WHERE p.universe=$1 AND p.epoch=$2 AND p.closes_at=$3 ORDER BY r.at_ms,r.id")
            .bind(u.0).bind(e.0).bind(closes_at).fetch_all(&mut **tx).await.map_err(db_error)?;
    let mut ads = Vec::with_capacity(ad_values.len());
    for data in ad_values {
        let mut ad: PrintedAd = decode(data)?;
        if let Some(path) = &ad.artwork
            && !still_public(tx, u, e, path).await?
        {
            ad.artwork = None;
        }
        ads.push(ad);
    }
    let edition = PrintedEdition {
        summary: EditionSummary {
            rehearsal: sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM press_production WHERE NOT superseded AND universe=$1 AND epoch=$2 AND deadline=$3 AND rehearsal)")
                .bind(u.0).bind(e.0).bind(closes_at).fetch_one(&mut **tx).await.map_err(db_error)?,
            id,
            number,
            published_at: closes_at,
            masthead: draft.masthead,
            headline: articles[0].headline.clone(),
        },
        articles,
        ads,
        figures: draft.figures,
    };
    sqlx::query("INSERT INTO press_editions(id,universe,epoch,closes_at,number,edition) VALUES($1,$2,$3,$4,$5,$6)")
            .bind(id).bind(u.0).bind(e.0).bind(closes_at).bind(number).bind(encode(&edition)?).execute(&mut **tx).await.map_err(db_error)?;
    let printed_ids: Vec<Uuid> = edition.articles.iter().map(|article| article.id).collect();
    // Running-order IDs refer to drafts; jobs use the permanent clipping IDs in
    // the corresponding printed positions. Legacy and direct publishers illustrate the lead.
    sqlx::query(
        "INSERT INTO press_illustrations(edition,inside_edition,clipping)
        SELECT CASE WHEN printed.position=1 THEN $1::uuid END,
               CASE WHEN printed.position>1 THEN $1::uuid END,printed.id FROM unnest($2::uuid[]) WITH ORDINALITY AS printed(id,position)
        LEFT JOIN press_production p ON NOT p.superseded AND (p.universe,p.epoch,p.deadline)=($3,$4,$5)
        WHERE CASE WHEN p.art_selection IS NULL THEN printed.position=1
                   ELSE p.selection[printed.position::int]=ANY(p.art_selection) END",
    )
    .bind(id)
    .bind(printed_ids)
    .bind(u.0)
    .bind(e.0)
    .bind(closes_at)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    let members: Vec<Uuid> = sqlx::query_scalar(
        "SELECT player FROM universe_memberships WHERE universe=$1 ORDER BY player",
    )
    .bind(u.0)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    for p in members {
        notice(tx, u, e, PlayerId(p), id, "Edition", closes_at).await?;
    }
    Ok((edition, true))
}
/// Append the official public notices after the editor's lineup. Selection and
/// illustration positions keep their original meaning. A missed edition leaves
/// the declarations pending until an edition actually commits.
async fn print_war_declarations(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    edition: Uuid,
    at: i64,
) -> Result<Option<Clipping>, StoreError> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT w.id,d.body FROM alliance_wars w JOIN press_war_declarations d ON d.war=w.id
         WHERE w.universe=$1 AND w.epoch=$2 AND w.declared_at<=$3 AND d.clipping IS NULL
         ORDER BY w.declared_at,w.id",
    )
    .bind(u.0)
    .bind(e.0)
    .bind(at)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    if rows.is_empty() {
        return Ok(None);
    }
    let (ids, lines): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
    let article = ArticleDraft {
        author_id: None,
        byline: "Office of the Editor".into(),
        section: "Public notices".into(),
        headline: "Alliance war declarations".into(),
        dek: String::new(),
        body: lines.join("\n\n"),
        image: None,
        corrects: None,
        sources: vec![],
        quotes: vec![],
    };
    let clipping = print_article(tx, u, e, edition, at, article).await?;
    sqlx::query("UPDATE press_war_declarations SET clipping=$2 WHERE war=ANY($1)")
        .bind(&ids)
        .bind(clipping.id)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(Some(clipping))
}

async fn print_article(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    edition: Uuid,
    at: i64,
    mut a: ArticleDraft,
) -> Result<Clipping, StoreError> {
    let recipients = prepare_print_article(tx, u, e, at, &mut a).await?;
    let credit = authors::resolve_credit(tx, u, e, at, &a).await?;
    let article = Clipping {
        mentions: Vec::new(),
        author_id: credit.staff.or(credit.house),
        id: Uuid::new_v4(),
        edition,
        byline: a.byline,
        section: a.section,
        headline: a.headline,
        dek: a.dek,
        body: a.body,
        image: a.image,
        corrects: a.corrects,
    };
    // A controlled press clock can be ahead of the account history clock.
    // Never attach a player who acquires this name after we go to print.
    let name_cutoff = at.min(now(tx).await?);
    // Source links and original quotes stay on the desk; only the article is public.
    sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data,credited_staff,credited_house) VALUES($1,$2,$3,'Clipping',$4,$5,$6,$7)")
        .bind(article.id).bind(u.0).bind(e.0).bind(at).bind(json!({"article":article,"sources":a.sources,"quotes":a.quotes,"name_cutoff":name_cutoff})).bind(credit.staff).bind(credit.house).execute(&mut **tx).await.map_err(db_error)?;
    for p in recipients {
        let member: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM universe_memberships WHERE universe=$1 AND player=$2)",
        )
        .bind(u.0)
        .bind(p.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
        if member {
            notice(tx, u, e, p, article.id, "Clipping", at).await?
        }
    }
    Ok(article)
}

pub(crate) async fn prepare_print_article(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    at: i64,
    a: &mut ArticleDraft,
) -> Result<BTreeSet<PlayerId>, StoreError> {
    if let Some(image) = &a.image
        && !still_public(tx, u, e, &image.src).await?
    {
        a.image = None;
    }
    check_article(tx, u, e, at, a, |error, _| error).await
}

// Access to an uploaded alliance image can change between filing and press time.
async fn still_public(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    path: &str,
) -> Result<bool, StoreError> {
    if newspaper_alliance_media(path).is_none() {
        return Ok(true);
    }
    match check_artwork(tx, u, e, path).await {
        Ok(()) => Ok(true),
        Err(StoreError::NotFound) => Ok(false),
        Err(error) => Err(error),
    }
}

pub(crate) async fn check_article(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    at: i64,
    a: &ArticleDraft,
    diagnose: impl Fn(StoreError, &str) -> StoreError,
) -> Result<BTreeSet<PlayerId>, StoreError> {
    for (name, value) in [
        ("byline", &a.byline),
        ("section", &a.section),
        ("headline", &a.headline),
        ("body", &a.body),
    ] {
        if !orbit_application::readable_public_text(value) {
            return Err(diagnose(
                StoreError::Conflict,
                &format!("{name} must contain readable text."),
            ));
        }
    }
    if !a.dek.is_empty() && !orbit_application::readable_public_text(&a.dek) {
        return Err(diagnose(
            StoreError::Conflict,
            "dek must contain readable text or be empty.",
        ));
    }
    if let Some(image) = &a.image {
        check_artwork(tx, u, e, &image.src).await.map_err(|e| {
            diagnose(
                e,
                "image.src is unavailable. Omit image or choose an exact cleared photo URL.",
            )
        })?;
        if !orbit_application::readable_public_text(&image.alt)
            || !orbit_application::readable_public_text(&image.caption)
        {
            return Err(diagnose(
                StoreError::Conflict,
                "The image needs readable alt text and a caption.",
            ));
        }
    }
    if let Some(id) = a.corrects
        && record(tx, u, e, DeskKind::Clipping, id)
            .await
            .map_err(|e| diagnose(e, "corrects must identify an existing printed clipping."))?
            .at
            > at
    {
        return Err(diagnose(
            StoreError::NotFound,
            "The corrected clipping must already be in print.",
        ));
    }
    let letters = desk::references(tx, u, e, at, &a.sources, &diagnose).await?;
    let (mut cited_statements, mut recipients): (Vec<String>, BTreeSet<PlayerId>) = letters
        .into_iter()
        .map(|(body, player)| (body, PlayerId(player)))
        .unzip();
    for q in &a.quotes {
        let r = record(tx, u, e, DeskKind::Reply, q.reply).await.map_err(|e|diagnose(e,"quotes[].reply must refer to the player’s Reply, not the interview question or tip."))?;
        if r.at > at
            || q.text.trim().is_empty()
            || !r.data["body"]
                .as_str()
                .is_some_and(|body| body.contains(&q.text))
            || ![&a.headline, &a.dek, &a.body]
                .iter()
                .any(|s| s.contains(&q.text))
        {
            return Err(diagnose(
                StoreError::Conflict,
                "quotes[].text must be a verbatim excerpt of its Reply and appear verbatim in the filed article. Use a paraphrase without quotation marks if necessary.",
            ));
        }
        recipients.insert(decode::<PlayerId>(r.data["player"].clone())?);
    }
    for s in &a.sources {
        match s.kind.as_str() {
            "Reply" | "Interview" => {
                let r = record(
                    tx,
                    u,
                    e,
                    if s.kind == "Reply" {
                        DeskKind::Reply
                    } else {
                        DeskKind::Interview
                    },
                    s.id,
                )
                .await?;
                recipients.insert(decode::<PlayerId>(r.data["player"].clone())?);
            }
            "Tip" | "Dispute" => {
                let r = record(
                    tx,
                    u,
                    e,
                    if s.kind == "Tip" {
                        DeskKind::Tip
                    } else {
                        DeskKind::Dispute
                    },
                    s.id,
                )
                .await?;
                cited_statements.push(
                    r.data["body"]
                        .as_str()
                        .ok_or(StoreError::CorruptData)?
                        .to_owned(),
                );
            }
            _ => {}
        }
    }
    for field in [&a.headline, &a.dek, &a.body] {
        if !verified_quotes(field, &a.quotes, &cited_statements) {
            return Err(diagnose(
                StoreError::Conflict,
                "A quoted passage in the headline, dek or body has no exact match in a cited tip, dispute, publishable reader letter or reply. Remove quotation marks around nicknames, ad headlines or paraphrases; quote interviews using their Reply ID and exact text.",
            ));
        }
    }
    Ok(recipients)
}

// Consume a whole verified utterance before inspecting its punctuation. Splitting
// on each quotation mark breaks a speaker's nested quotation into false fragments.
fn verified_quotes(mut text: &str, replies: &[QuotedReply], statements: &[String]) -> bool {
    while let Some((at, opening)) = text
        .char_indices()
        .find(|(_, c)| matches!(c, '"' | '“' | '”'))
    {
        let closing = match opening {
            '“' => '”',
            '"' => '"',
            _ => return false,
        };
        let content = &text[at + opening.len_utf8()..];
        let Some((end, _)) = content.rmatch_indices(closing).find(|(end, _)| {
            let quote = &content[..*end];
            // A speaker may have used quotation marks inside a filed excerpt.
            // Match both delimiters and every byte between them in one source.
            let delimited = &text[at..at + opening.len_utf8() + end + closing.len_utf8()];
            !quote.trim().is_empty()
                && (replies
                    .iter()
                    .any(|q| q.text == quote || q.text.contains(delimited))
                    || statements.iter().any(|s| s.contains(quote)))
        }) else {
            return false;
        };
        text = &content[end + closing.len_utf8()..];
    }
    true
}
#[cfg(test)]
mod quote_tests {
    use super::*;
    #[test]
    fn exact_nested_source_keeps_its_words_and_quoting_punctuation() {
        let line = "She said “wait” and called it (Reply 92af85fc-43ac-4a36-96a1-518a89cb267c).";
        let replies = [QuotedReply {
            reply: Uuid::nil(),
            text: line.into(),
        }];
        assert!(verified_quotes(
            &format!("The pilot said, “{line}”"),
            &replies,
            &[]
        ));
        let marks = ["“", "”"].map(|mark| QuotedReply {
            reply: Uuid::nil(),
            text: mark.into(),
        });
        assert!(!verified_quotes("“invented”", &marks, &[]));
        assert!(verified_quotes(line, &replies, &[]));
        assert!(verified_quotes(&format!("“{line}”"), &[], &[line.into()]));
        assert!(!verified_quotes(
            &format!("“{line}” and “invented”"),
            &replies,
            &[]
        ));
    }
}
