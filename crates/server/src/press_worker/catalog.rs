//! One schema is served through MCP and translated to Responses function tools.
use orbit_storage_postgres::press_worker::permitted;
use serde_json::{Value, json};

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
}
fn array(items: Value) -> Value {
    json!({"type":"array","items":items})
}
pub fn tools(purpose: &str) -> Vec<Value> {
    let text = json!({"type":"string"});
    let uuid = json!({"type":"string","description":"Exact UUID returned by a newsroom tool"});
    let int = json!({"type":"integer"});
    let boolean = json!({"type":"boolean"});
    let kind = json!({"type":"string","enum":["Tip","Dispute","Story","Note","Interview","Reply","Clipping","Ad"]});
    let source = array(object(
        json!({"kind":{"type":"string","description":"Desk record kind, Observation for history, Lookup for current universe evidence read this turn, or ReaderLetter for a letter explicitly marked may_print."},"id":uuid}),
        &["kind", "id"],
    ));
    let evidence = object(
        json!({"kind":text,"query":text,"id":uuid,"player":uuid,"alliance":uuid,
        "coordinates":object(json!({"galaxy":int,"system":int,"position":int}),&["galaxy","system","position"]),
        "from_ms":int,"until_ms":int,"limit":int,"after":object(json!({"at":int,"id":uuid}),&["at","id"])}),
        &[],
    );
    let image = object(
        json!({"src":text,"alt":text,"caption":text}),
        &["src", "alt", "caption"],
    );
    let quote = object(json!({"reply":uuid,"text":text}), &["reply", "text"]);
    let mut tools = Vec::new();
    let mut add = |name: &str, description: &str, schema: Value| {
        if permitted(purpose, name) {
            tools.push(json!({"name":name,"description":description,"inputSchema":schema}));
        }
    };
    add(
        "read_reader_response",
        "Read one letter and its editorial decision by letter ID, or browse letters newest first and get vote counts for a clipping. Omit clipping to browse printable letters across editions. A returned positive may_print permits citation as ReaderLetter; keep anonymous letters unsigned. Use the returned before cursor for older letters.",
        object(json!({"letter":uuid,"clipping":uuid,"before":uuid}), &[]),
    );
    add(
        "read_guidance_history",
        "Read current and retired versions of a standing editorial memo in one scope. Use the returned before cursor for earlier versions.",
        object(json!({"scope":text,"before":uuid}), &["scope"]),
    );
    add(
        "retire_guidance",
        "Retire an obsolete standing instruction with a reason; history and its reader feedback stay on file.",
        object(json!({"lesson":uuid,"reason":text}), &["lesson", "reason"]),
    );
    add(
        "review_reader_letters",
        "Decide every pending letter in the handoff batch. Each reason is private. paper and desk adopt cumulative instructions and need the previous lesson ID when replacing an active memo. reinforce links a standing lesson by its ID or its source letter ID (including an earlier decision in this batch). investigate opens a factual dispute. file retains a letter without adopting it. Finishes this meeting.",
        object(
            json!({"decisions":array(object(json!({"letter":uuid,"disposition":{"type":"string","enum":["file","paper","desk","investigate","reinforce"]},"reason":text,"instruction":text,"lesson":uuid}),&["letter","disposition","reason"]))}),
            &["decisions"],
        ),
    );
    add(
        "read_field_guide",
        "Read Orbit mechanics and this universe's active public catalog. Use a topic such as Cruiser, salvage, scores or moonshots, or index for all topics and enabled items. Ships include both directions of rapid fire. Mechanics are background, never evidence that any player acted.",
        object(json!({"topic":text}), &["topic"]),
    );
    add(
        "look_up_universe",
        "Look up currently public universe, player, alliance, planet, moon or debris evidence. Read by id; cite the returned id as Lookup.",
        evidence.clone(),
    );
    add(
        "search_observations",
        "Search recorded public events by time, coordinates, player, alliance or text; reopen a citation by id. Cite the returned id as Observation.",
        evidence,
    );
    add(
        "search_newsroom",
        "Find attributable tips, disputes, notes, interviews, replies, classifieds, display ads, story files and clippings. Search text also matches IDs and coordinates.",
        object(
            json!({"text":text,"kind":kind,"since":int,"until":int,"limit":int}),
            &[],
        ),
    );
    add(
        "read_record",
        "Read the full current newsroom record, including provenance and edit revision.",
        object(json!({"kind":kind,"id":uuid}), &["kind", "id"]),
    );
    add(
        "list_staff",
        "See bylines, beats, personnel changes and staff identifiers.",
        object(json!({}), &[]),
    );
    add(
        "list_copy",
        "Read the filed articles alongside their cited public observations and readable times. Each draft has a stable id and a revision for edit_copy.",
        object(json!({}), &[]),
    );
    add(
        "open_story",
        "Open a shared investigation with a handoff for other reporters.",
        object(json!({"title":text,"handoff":text}), &["title", "handoff"]),
    );
    add(
        "revise_story",
        "Update, close or reopen a shared story; include every source to retain and use its latest revision.",
        object(
            json!({"story":uuid,"revision":int,"title":text,"handoff":text,"closed":boolean,"sources":source}),
            &["story", "revision", "title", "handoff", "closed", "sources"],
        ),
    );
    add(
        "create_note",
        "Write a newsroom notebook entry. Other staff can read it.",
        object(
            json!({"story":uuid,"body":text,"sources":source}),
            &["body", "sources"],
        ),
    );
    add(
        "update_note",
        "Revise your own notebook entry with optimistic concurrency.",
        object(
            json!({"note":uuid,"revision":int,"body":text,"sources":source}),
            &["note", "revision", "body", "sources"],
        ),
    );
    add(
        "delete_note",
        "Discard your own working note at its latest revision.",
        object(json!({"note":uuid,"revision":int}), &["note", "revision"]),
    );
    add(
        "request_comment",
        "Send a question about a story to a real player's inbox. A byline and deadline are supplied by the press.",
        object(
            json!({"story":uuid,"player":uuid,"question":text}),
            &["story", "player", "question"],
        ),
    );
    add(
        "await_comment",
        "End this turn while awaiting your interview. Its reply or the filing deadline will give you a fresh turn.",
        object(json!({"interview":uuid}), &["interview"]),
    );
    add(
        "set_brief",
        "Finish the editorial meeting with a shared brief and distinct instructions for each desk.",
        object(
            json!({"brief":text,"assignments":object(json!({"salvage":text,"community":text,"diplomacy":text}),&["salvage","community","diplomacy"])}),
            &["brief", "assignments"],
        ),
    );
    add(
        "file_story",
        "File one complete clipping and end the turn. Use line breaks for paragraphs. Use natural attribution in prose. Put verified record kinds and IDs only in structured sources, quotes and corrects. Supply exact reply text for every direct quote. For a correction supply the original clipping ID. For a cleared archive photo write a short, funny caption in your own voice and separate literal alt text.",
        object(
            json!({
                "section":text,"headline":text,"dek":text,"body":text,"image":image,"corrects":uuid,"sources":source,"quotes":array(quote)
            }),
            &["section", "headline", "body", "sources", "quotes"],
        ),
    );
    add(
        "edit_copy",
        "Line-edit a reporter's unpublished filing. Read list_copy for id and revision. Supply the complete replacement for each field you change; an empty dek cuts the subheadline. Preserve facts and verbatim interview quotations. Byline, sources and other metadata stay with the filing. Use the returned revision for another edit to this piece. This does not select the article or end the turn.",
        object(
            json!({"id":uuid,"revision":int,"headline":text,"dek":text,"body":text}),
            &["id", "revision"],
        ),
    );
    add(
        "select_for_edition",
        "Lay out three distinct stories, lead first. List the accepted filed-copy IDs in reading order. A short first selection commissions the uncovered slots once; after the final layout the publisher can use public-register briefs to fill remaining space.",
        object(
            json!({"articles":array(uuid.clone()),"checks":array(object(json!({"copy":uuid,"revision":int,"lessons":array(uuid.clone()),"assessment":text}),&["copy","revision","lessons","assessment"]))}),
            &["articles"],
        ),
    );
    add(
        "dismiss_staff",
        "Dismiss a reporter for an editorial decision, record the reason and hire a named successor on the same desk. Old bylines stand. Supply a brief public_reason for the printed personnel notice (160 characters) and a reader-facing replacement_bio (360 characters). Keep private deliberations in reason and operating instructions in replacement_persona.",
        object(
            json!({"staff":uuid,"reason":text,"replacement_byline":text,"replacement_persona":text,"replacement_bio":text,"public_reason":text}),
            &[
                "staff",
                "reason",
                "replacement_byline",
                "replacement_persona",
                "replacement_bio",
                "public_reason",
            ],
        ),
    );
    tools
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reporter_cannot_publish_or_fire_the_editor() {
        let names = tools("report")
            .into_iter()
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        assert!(names.iter().any(|n| n == "file_story"));
        assert!(!names.iter().any(|n| matches!(
            n.as_str(),
            "edit_copy" | "select_for_edition" | "dismiss_staff" | "set_brief"
        )));
        assert!(tools("edit").iter().any(|t| t["name"] == "edit_copy"));
        assert!(tools("publish").is_empty());
    }
}
