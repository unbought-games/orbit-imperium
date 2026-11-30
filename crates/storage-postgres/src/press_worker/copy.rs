//! Keep citations in the private source list. A UUID in an authenticated quote
//! is the source's wording and stays byte-for-byte intact.
use orbit_application::{ArticleDraft, QuotedReply, SourceRef, StoreError};
use std::ops::Range;
use uuid::Uuid;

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
            "Lookup",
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
    // Only an entire UUID inside one such excerpt can be protected by it.
    for q in quotes.iter().filter(|q| q.text.len() >= 32) {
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
