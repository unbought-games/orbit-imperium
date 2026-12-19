use super::*;

async fn recipient_report(
    tx: &mut Tx<'_>,
    b: Binding,
    id: Uuid,
) -> Result<(i64, Value), StoreError> {
    let (at,source):(i64,Value)=sqlx::query_as("SELECT r.at_ms,r.data->'payloads'->(p.recipient::text) FROM mission_reports r JOIN mission_report_recipients p ON p.report=r.id WHERE r.universe=$1 AND r.id=$2 AND p.recipient=$3")
        .bind(b.universe.0).bind(id).bind(b.player.0).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
    Ok((at, source))
}

pub(super) async fn attachment(
    tx: &mut Tx<'_>,
    b: Binding,
    id: Uuid,
    anonymous: bool,
) -> Result<PressAttachment, StoreError> {
    let (at, source) = recipient_report(tx, b, id).await?;
    press_report_attachment(id, at, &source, anonymous)
}
struct TipSubmission<'a> {
    body: &'a str,
    anonymous: bool,
    context: Option<&'a str>,
    report: Option<Uuid>,
    share_appearance: bool,
    clipping: Option<Uuid>,
}
async fn submit_tip(
    tx: &mut Tx<'_>,
    b: Binding,
    at: i64,
    submission: TipSubmission<'_>,
) -> Result<Uuid, StoreError> {
    let TipSubmission {
        body,
        anonymous,
        context,
        report,
        share_appearance,
        clipping,
    } = submission;
    text(body, 4000)?;
    if let Some(context) = context {
        text(context, 300)?;
    }
    let article = match clipping {
        Some(id) => Some(record(tx, b.universe, b.epoch, DeskKind::Clipping, id).await?),
        None => None,
    };
    // Rehearsals can print a clipping ahead of the player API's wall clock.
    let at = article.as_ref().map_or(at, |article| at.max(article.at));
    if share_appearance && (anonymous || report.is_none()) {
        return Err(StoreError::Conflict);
    }
    let attachment_source = if let Some(id) = report {
        Some((id, recipient_report(tx, b, id).await?))
    } else {
        None
    };
    let attached = attachment_source
        .as_ref()
        .map(|(id, (at, source))| press_report_attachment(*id, *at, source, anonymous))
        .transpose()?;
    let author = if anonymous {
        None
    } else {
        Some(signed_source(tx, b).await?)
    };
    let kind = if clipping.is_some() {
        DeskKind::Dispute
    } else {
        DeskKind::Tip
    };
    let data = json!({"body":body,"author":author,"attribution":if anonymous{"Anonymous"}else{"Signed"},"context":context.filter(|_| !anonymous),"attachment":attached,"clipping":clipping});
    let id = insert(tx, b.universe, b.epoch, kind, at, data).await?;
    if share_appearance && let Some((_, (_, source))) = &attachment_source {
        crate::press_art_evidence::freeze_shared_liveries(tx, b, id, source).await?;
    }
    sqlx::query("INSERT INTO press_source_identities(source,account,player) VALUES($1,$2,$3)")
        .bind(id)
        .bind(b.account.0)
        .bind(b.player.0)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    if let Some(article) = article {
        let headline = article.data["article"]["headline"]
            .as_str()
            .ok_or(StoreError::CorruptData)?;
        insert(tx,b.universe,b.epoch,DeskKind::Story,at,json!({
            "title":format!("Dispute: {headline}"),"handoff":"Review the disputed clipping and the reader’s evidence.",
            "closed":false,"sources":[{"kind":"Dispute","id":id},{"kind":"Clipping","id":article.id}]
        })).await?;
    }
    Ok(id)
}
pub(super) async fn placement(
    tx: &mut Tx<'_>,
    b: Binding,
    closes_at: i64,
) -> Result<Option<PrintedAd>, StoreError> {
    let v:Option<Value>=sqlx::query_scalar("SELECT r.data FROM press_placements p JOIN press_records r ON r.id=p.source WHERE p.universe=$1 AND p.epoch=$2 AND p.closes_at=$3 AND p.author=$4")
        .bind(b.universe.0).bind(b.epoch.0).bind(closes_at).bind(b.player.0).fetch_optional(&mut **tx).await.map_err(db_error)?;
    v.map(decode).transpose()
}
async fn apply(
    tx: &mut Tx<'_>,
    b: Binding,
    at: i64,
    action: PressAction,
) -> Result<Uuid, StoreError> {
    let u = b.universe;
    let e = b.epoch;
    match action {
        PressAction::SetArticleVote { clipping, vote } => {
            feedback::set_vote(tx, b, at, clipping, vote).await
        }
        PressAction::WriteToEditor {
            clipping,
            body,
            anonymous,
            passage,
            may_print,
        } => {
            feedback::submit_letter(
                tx,
                b,
                at,
                feedback::Letter {
                    clipping,
                    body,
                    anonymous,
                    passage,
                    may_print,
                },
            )
            .await
        }
        PressAction::SubmitTip {
            body,
            anonymous,
            context,
            report,
            share_appearance,
        } => {
            submit_tip(
                tx,
                b,
                at,
                TipSubmission {
                    body: &body,
                    anonymous,
                    context: context.as_deref(),
                    report,
                    share_appearance,
                    clipping: None,
                },
            )
            .await
        }
        PressAction::Dispute {
            body,
            anonymous,
            clipping,
            report,
            share_appearance,
        } => {
            submit_tip(
                tx,
                b,
                at,
                TipSubmission {
                    body: &body,
                    anonymous,
                    context: None,
                    report,
                    share_appearance,
                    clipping: Some(clipping),
                },
            )
            .await
        }
        PressAction::PlaceAd {
            closes_at,
            kind,
            headline,
            body,
            artwork: art,
            clipping,
        } => {
            if closes_at != next_closes_at(tx, b, at).await? {
                return Err(StoreError::Conflict);
            }
            if let Some(path) = &art {
                check_artwork(tx, u, e, path).await?;
            }
            text(&headline, 120)?;
            text(&body, 1200)?;
            if let Some(id) = clipping {
                record(tx, u, e, DeskKind::Clipping, id).await?;
            }
            let existing = placement(tx, b, closes_at).await?;
            let id = existing.as_ref().map(|a| a.id).unwrap_or_else(Uuid::new_v4);
            let data = encode(PrintedAd {
                id,
                author: b.player,
                author_name: player_name(tx, u, b.player).await?,
                kind,
                headline,
                body,
                artwork: art,
                clipping,
            })?;
            if existing.is_some() {
                sqlx::query(
                    "UPDATE press_records SET data=$2,at_ms=$3,revision=revision+1 WHERE id=$1",
                )
                .bind(id)
                .bind(data)
                .bind(at)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
            } else {
                sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Ad',$4,$5)")
                    .bind(id).bind(u.0).bind(e.0).bind(at).bind(data).execute(&mut **tx).await.map_err(db_error)?;
                sqlx::query("INSERT INTO press_placements(universe,epoch,closes_at,author,source) VALUES($1,$2,$3,$4,$5)")
                    .bind(u.0).bind(e.0).bind(closes_at).bind(b.player.0).bind(id).execute(&mut **tx).await.map_err(db_error)?;
            }
            Ok(id)
        }
        PressAction::WithdrawAd { closes_at } => {
            if closes_at != next_closes_at(tx, b, at).await? {
                return Err(StoreError::Conflict);
            }
            let ad = placement(tx, b, closes_at)
                .await?
                .ok_or(StoreError::NotFound)?;
            sqlx::query("DELETE FROM press_records WHERE id=$1")
                .bind(ad.id)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
            Ok(ad.id)
        }
        PressAction::Reply { interview, body } => {
            correspondence::respond(tx, b, interview, at, body, None).await
        }
        PressAction::Respond {
            interview,
            body,
            on_record,
        } => correspondence::respond(tx, b, interview, at, body, Some(on_record)).await,
        PressAction::WriteToAuthor { clipping, body } => {
            correspondence::write_to_author(tx, b, clipping, at, body).await
        }
        PressAction::Decline { interview } => correspondence::decline(tx, b, interview, at).await,
        PressAction::MutePress { muted } => correspondence::mute(tx, b, muted).await,
        PressAction::ReadNotice { notice } => {
            mark_notice_read(tx, b, notice, at).await?;
            Ok(notice)
        }
    }
}
impl PgStore {
    pub(crate) async fn commit_press(
        &self,
        q: PressCommandRequest,
    ) -> Result<PressReceipt, StoreError> {
        let b = q.context.binding;
        let mut tx = self.begin_tx(self.admission_pool()?).await?;
        scope(&mut tx, b.universe, b.epoch).await?;
        crate::binding::check_read(&mut tx, b).await?;
        let op = Operation::new(
            b.universe,
            b.epoch,
            b.player.0,
            false,
            q.command_id,
            &q.action,
        )?;
        if let Some(id) = op.replay(&mut tx).await? {
            return Ok(PressReceipt {
                command_id: q.command_id,
                id,
            });
        }
        crate::command_window::check(&mut tx, q.command_id).await?;
        if !matches!(
            q.action,
            PressAction::ReadNotice { .. }
                | PressAction::Decline { .. }
                | PressAction::MutePress { .. }
        ) {
            let intake: Option<bool> = sqlx::query_scalar(
                "SELECT intake FROM press_activation WHERE universe=$1 AND epoch=$2 FOR SHARE",
            )
            .bind(b.universe.0)
            .bind(b.epoch.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?;
            if intake == Some(false) {
                return Err(StoreError::Conflict);
            }
            crate::binding::require_gameplay(&mut tx, b.universe, b.player).await?;
        }
        crate::bots::charge(&mut tx, b, "social", q.command_id, true).await?;
        let at = now(&mut tx).await?;
        let id = apply(&mut tx, b, at, q.action).await?;
        op.remember(&mut tx, id).await?;
        crate::updates::invalidate_viewer(&mut tx, b.universe, b.epoch, b.player).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(PressReceipt {
            command_id: q.command_id,
            id,
        })
    }
}
