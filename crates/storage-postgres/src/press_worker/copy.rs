//! Keep citations in the private source list. A UUID in an authenticated quote
//! is the source's wording and stays byte-for-byte intact.
use orbit_application::{ArticleDraft, QuotedReply, SourceRef, StoreError};
use serde_json::Value;
use std::collections::BTreeSet;
use std::ops::Range;
use uuid::Uuid;

use super::{Turn, Tx, evidence};
use crate::db_error;

pub(super) fn prepare(draft: &mut ArticleDraft) -> Result<(), StoreError> {
    for field in [&mut draft.headline, &mut draft.dek, &mut draft.body] {
        *field = clean(field, &mut draft.sources, &draft.quotes, true)?;
    }
    for field in [&mut draft.byline, &mut draft.section] {
        *field = clean(field, &mut draft.sources, &[], false)?;
    }
    if let Some(image) = &mut draft.image {
        for field in [&mut image.alt, &mut image.caption] {
            *field = clean(field, &mut draft.sources, &[], false)?;
        }
    }
    Ok(())
}

// A 13-digit number may also be a perfectly good cargo manifest. Only reject
// numbers identified as times by the source or explicitly labeled as timestamps.
pub(super) async fn check_observed_times(
    tx: &mut Tx<'_>,
    turn: &Turn,
    draft: &ArticleDraft,
) -> Result<(), StoreError> {
    crate::press_evidence::release::validate(tx, turn.production, std::slice::from_ref(draft))
        .await?;
    let mut numbers = BTreeSet::new();
    for field in [&draft.headline, &draft.dek, &draft.body] {
        collect_millis(field, &draft.quotes, true, &mut numbers)?;
    }
    collect_millis(&draft.section, &[], false, &mut numbers)?;
    if let Some(image) = &draft.image {
        for field in [&image.alt, &image.caption] {
            collect_millis(field, &[], false, &mut numbers)?;
        }
    }
    if numbers.is_empty() {
        return Ok(());
    }
    reject_time(&numbers, turn.deadline)?;
    let observations: Vec<_> = draft
        .sources
        .iter()
        .filter(|s| s.kind == "Observation")
        .map(|s| s.id)
        .collect();
    let history: Vec<_> = draft
        .sources
        .iter()
        .filter(|s| s.kind == "History")
        .map(|s| s.id)
        .collect();
    let rows: Vec<(i64, Value)> = sqlx::query_as(
        "SELECT observed_at, facts FROM press_observations WHERE universe=$1 AND epoch=$2 AND id=ANY($3)
        UNION ALL SELECT at_ms, facts FROM press_history WHERE universe=$1 AND epoch=$2 AND id=ANY($4)",
    )
    .bind(turn.universe).bind(turn.epoch).bind(observations).bind(history)
    .fetch_all(&mut **tx).await.map_err(db_error)?;
    for (observed_at, facts) in rows {
        reject_time(&numbers, observed_at)?;
        for key in evidence::FACT_TIMES {
            if let Some(at) = facts[*key].as_i64() {
                reject_time(&numbers, at)?;
            }
        }
    }
    Ok(())
}

fn reject_time(numbers: &BTreeSet<i64>, at: i64) -> Result<(), StoreError> {
    if numbers.contains(&at)
        && let Some(utc) = evidence::utc_time(at)
    {
        return Err(StoreError::PressFiling(format!(
            "{at} is a Unix millisecond timestamp ({utc}). Use a readable UTC time, an elapsed interval or omit it if the clock isn't the story."
        )));
    }
    Ok(())
}

fn collect_millis(
    text: &str,
    quotes: &[QuotedReply],
    allow_quotes: bool,
    numbers: &mut BTreeSet<i64>,
) -> Result<(), StoreError> {
    let protected = if allow_quotes {
        quoted_ranges(text, quotes)
    } else {
        Vec::new()
    };
    let mut offset = 0;
    for run in text
        .as_bytes()
        .chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit())
    {
        let start = offset;
        offset += run.len();
        if run.len() != 13
            || !run[0].is_ascii_digit()
            || protected
                .iter()
                .any(|span| span.start <= start && offset <= span.end)
        {
            continue;
        }
        let after = &text[offset..];
        let next_word = after
            .trim_start()
            .split(|c: char| !c.is_alphabetic())
            .next()
            .unwrap_or("");
        if ["metal", "crystal", "deuterium", "points"]
            .iter()
            .any(|unit| next_word.eq_ignore_ascii_case(unit))
        {
            continue;
        }
        let value: i64 = text[start..offset]
            .parse()
            .expect("13 ASCII digits fit i64");
        numbers.insert(value);
        let label = text[..start]
            .trim_end_matches([' ', '=', ':'])
            .split_whitespace()
            .next_back()
            .unwrap_or("");
        if ["game_at", "observed_at", "sampled_at", "timestamp"]
            .iter()
            .any(|key| label.eq_ignore_ascii_case(key))
        {
            reject_time(numbers, value)?;
        }
    }
    Ok(())
}

fn uuid_at(text: &str) -> Option<usize> {
    if !text.as_bytes().first()?.is_ascii_hexdigit() {
        return None;
    }
    [36, 32]
        .into_iter()
        .find(|n| text.get(..*n).is_some_and(|s| Uuid::parse_str(s).is_ok()))
}

fn citation(text: &str) -> Option<(usize, Vec<SourceRef>)> {
    let closing = match text.as_bytes().first()? {
        b'(' => ')',
        b'[' => ']',
        _ => return None,
    };
    let end = text.find(closing)?;
    let mut refs = Vec::new();
    for pair in text[1..end].split([',', ';']) {
        let pair = pair.trim();
        let separator = pair.find(|c: char| c == ':' || c.is_whitespace())?;
        let kind = [
            "Tip",
            "Dispute",
            "Story",
            "Note",
            "Interview",
            "Reply",
            "Clipping",
            "Ad",
            "Observation",
            "History",
            "Lookup",
            "ReaderLetter",
        ]
        .into_iter()
        .find(|kind| kind.eq_ignore_ascii_case(&pair[..separator]))?;
        let id = Uuid::parse_str(
            pair[separator..].trim_start_matches(|c: char| c == ':' || c.is_whitespace()),
        )
        .ok()?;
        refs.push(SourceRef {
            kind: kind.to_owned(),
            id,
        });
    }
    Some((end + 1, refs))
}

fn quoted_ranges(text: &str, quotes: &[QuotedReply]) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    // A typographic outer quotation can itself contain straight quotation
    // marks. Its entire contents are source material, including inner markers.
    let mut delimiters = Vec::new();
    for (at, c) in text
        .char_indices()
        .filter(|(_, c)| matches!(c, '"' | '“' | '”'))
    {
        if delimiters.last().is_some_and(|&(_, end)| c == end) {
            if let Some((start, _)) = delimiters.pop() {
                ranges.push(start..at + c.len_utf8());
            }
        } else if c != '”' {
            delimiters.push((at, if c == '“' { '”' } else { c }));
        }
    }
    // The desk also accepts a verbatim excerpt without outer quotation marks.
    // Protect whole UUIDs and millisecond timestamps inside these excerpts.
    for q in quotes.iter().filter(|q| q.text.len() >= 13) {
        ranges.extend(text.match_indices(&q.text).map(|(at, s)| at..at + s.len()));
    }
    ranges
}

fn clean(
    text: &str,
    sources: &mut Vec<SourceRef>,
    quotes: &[QuotedReply],
    allow_quotes: bool,
) -> Result<String, StoreError> {
    let protected = if allow_quotes {
        quoted_ranges(text, quotes)
    } else {
        Vec::new()
    };
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    while pos < text.len() {
        let rest = &text[pos..];
        if let Some((len, refs)) = citation(rest)
            && !protected
                .iter()
                .any(|span| span.start < pos + len && span.end > pos)
        {
            for source in refs {
                if !sources
                    .iter()
                    .any(|s| s.id == source.id && s.kind == source.kind)
                {
                    sources.push(source)
                }
            }
            let before = &text[..pos];
            pos += len;
            let next = text[pos..].chars().next();
            if next.is_none_or(|c| c.is_whitespace() || ".,;:!?)]".contains(c)) {
                let whitespace = out.len() - out.trim_end_matches([' ', '\t']).len();
                let last_quoted_byte = quotes
                    .iter()
                    .filter(|q| !q.text.is_empty())
                    .filter_map(|q| before.rfind(&q.text).map(|at| at + q.text.len()))
                    .max()
                    .unwrap_or(0);
                out.truncate(out.len() - whitespace.min(before.len() - last_quoted_byte));
            }
            if (out.is_empty() || out.ends_with('\n'))
                && !quotes
                    .iter()
                    .any(|q| !q.text.is_empty() && text[pos..].starts_with(&q.text))
            {
                pos += text[pos..].len() - text[pos..].trim_start_matches([' ', '\t']).len();
            }
            continue;
        }
        if let Some(len) = uuid_at(rest) {
            if !protected
                .iter()
                .any(|span| span.start <= pos && pos + len <= span.end)
            {
                return Err(StoreError::Conflict);
            }
            out.push_str(&rest[..len]);
            pos += len;
            continue;
        }
        let c = rest.chars().next().expect("position is within the text");
        out.push(c);
        pos += c.len_utf8();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const SOURCE: &str = "e0440584-e74a-4198-aed6-b9401dcec12c";
    const REPLY: &str = "92af85fc-43ac-4a36-96a1-518a89cb267c";

    #[test]
    fn raw_game_time_gets_readable_refiling_feedback_without_rejecting_large_amounts() {
        let at = 1_796_009_788_258;
        let mut numbers = BTreeSet::new();
        collect_millis(
            "At 1:50:9, a Cruiser arrived at 1796009788258.",
            &[],
            true,
            &mut numbers,
        )
        .unwrap();
        let StoreError::PressFiling(feedback) = reject_time(&numbers, at).unwrap_err() else {
            panic!("expected actionable filing feedback");
        };
        assert!(feedback.contains("2026-11-30 03:36:28 UTC"));
        numbers.clear();
        collect_millis(
            "At 03:36 UTC, 1796009788258 metal and 1234567890123 units changed hands.",
            &[],
            true,
            &mut numbers,
        )
        .unwrap();
        assert_eq!(numbers, BTreeSet::from([1_234_567_890_123]));
        reject_time(&numbers, at).unwrap();
        assert!(collect_millis("game_at: 1796009788258", &[], true, &mut numbers).is_err());
    }

    #[test]
    fn exact_reply_excerpts_and_attributed_quotes_keep_the_sources_digits() {
        let quote = QuotedReply {
            reply: Uuid::parse_str(REPLY).unwrap(),
            text: "timestamp: 1796009788258".into(),
        };
        for text in [
            "The pilot supplied timestamp: 1796009788258.",
            "The pilot wrote “at 1796009788258.”",
        ] {
            let mut numbers = BTreeSet::new();
            collect_millis(text, std::slice::from_ref(&quote), true, &mut numbers).unwrap();
            assert!(numbers.is_empty());
        }
        let mut numbers = BTreeSet::new();
        collect_millis(
            "“at 1796009788258” at 1796009788258",
            &[],
            true,
            &mut numbers,
        )
        .unwrap();
        assert_eq!(numbers, BTreeSet::from([1_796_009_788_258]));
    }
    #[test]
    fn citations_become_private_sources_while_direct_quotes_keep_their_exact_text() {
        let quote = format!("We called it (Observation {SOURCE}).");
        let mut draft:ArticleDraft=serde_json::from_value(json!({"byline":"Vera Wake","section":"Salvage","headline":"One field, two claims",
            "dek":format!("[Observation {SOURCE}] The recyclers were ready."),
            "body":format!("At 1:50:9 (Observation {SOURCE}), the field vanished.\n\n“We called it (Observation {SOURCE}).” (Reply {REPLY})"),
            "sources":[{"kind":"Observation","id":SOURCE}],"quotes":[{"text":quote,"reply":REPLY}]})).unwrap();
        prepare(&mut draft).unwrap();
        assert_eq!(draft.dek, "The recyclers were ready.");
        assert_eq!(
            draft.body,
            format!("At 1:50:9, the field vanished.\n\n“{quote}”")
        );
        assert_eq!(draft.quotes[0].text, quote);
        assert_eq!(draft.sources.len(), 2);
        assert_eq!(draft.sources[1].kind, "Reply");
        assert_eq!(draft.sources[1].id.to_string(), REPLY);
        draft.body = format!("{quote} (Reply {REPLY})");
        prepare(&mut draft).unwrap();
        assert_eq!(draft.body, quote);
        draft.quotes[0].text = format!("{quote} ");
        draft.body = format!("{quote} (Reply {REPLY})");
        prepare(&mut draft).unwrap();
        assert_eq!(draft.body, draft.quotes[0].text);
        draft.body = format!("“{quote}” The desk calls it {SOURCE}.");
        assert!(prepare(&mut draft).is_err());
    }
}
