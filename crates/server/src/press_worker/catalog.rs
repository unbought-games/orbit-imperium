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
    let record_kinds = [
        "Tip",
        "Dispute",
        "Story",
        "Note",
        "Interview",
        "Reply",
        "Clipping",
        "Ad",
    ];
    let kind = json!({"type":"string","enum":record_kinds});
    let sources = |for_article: bool| {
        let mut kinds = record_kinds.to_vec();
        kinds.extend(["Observation", "ReaderLetter"]);
        if for_article {
            if matches!(purpose, "write" | "revise") {
                kinds.push("History");
            } else {
                kinds.push("Lookup");
            }
        }
        array(object(
            json!({"kind":{"type":"string","enum":kinds,"description":"Use the returned source kind and ID. Only cite a ReaderLetter marked may_print."},"id":uuid}),
            &["kind", "id"],
        ))
    };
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
        "query_history",
        "Read-only SQLite SELECT on events(id TEXT citable as History, at_ms INTEGER, utc TEXT, kind TEXT, player TEXT, flight TEXT, place TEXT, facts JSON, tip TEXT) and players(id TEXT, name TEXT, bot INTEGER, retired INTEGER). Empty SQL shows coverage and UTC cutoffs. Filter to at most 20,000 input rows before SQL using kinds, from_ms inclusive, until_ms exclusive, player, flight or place. Up to 100 results.",
        object(
            json!({"sql":text,"kinds":array(text.clone()),"from_ms":int,"until_ms":int,"player":text,"flight":text,"place":text}),
            &["sql"],
        ),
    );
    add(
        "dispatch",
        "Send one independent researcher this exact question. Their results arrive after your own investigation.",
        object(json!({"question":text}), &["question"]),
    );
    add(
        "handoff",
        "Save the assignment result before stopping. Separate the short spoken summary from checked evidence, primary keys, credit and objections. Optional notebook replaces your private notes in full. Researchers and clean readers have no notebook.",
        object(
            json!({"summary":text,"evidence":text,"notebook":text}),
            &["summary", "evidence"],
        ),
    );
    add(
        "return_copy",
        "Ask this draft's own writer to revise. Identify a concrete reader problem or a verification gap.",
        object(json!({"id":uuid,"assignment":text}), &["id", "assignment"]),
    );
    add(
        "propose_contact",
        "Propose one message for the editor to consider. A question needs one story and a clear purpose. Personal notes must not solicit answers. Nothing is sent by this tool.",
        object(
            json!({"player":uuid,"story":uuid,"clipping":uuid,"interview":uuid,"personal":boolean,"body":{"type":"string","description":format!("320 chars maximum. No live coordinates. For reporting requests only, identify the story then end with one question. {}", include_str!("interview.md").trim())}}),
            &["player", "personal", "body"],
        ),
    );
    add(
        "review_contacts",
        "Read proposals before choosing any. Pass next_after as after to see the next page. Silence is fine.",
        object(json!({"after":uuid}), &[]),
    );
    add(
        "select_contact",
        "Send one reviewed message, unchanged, only if appropriate and eligible. No reminders.",
        object(json!({"proposal":uuid}), &["proposal"]),
    );
    add(
        "private_mail",
        "Read only your own private correspondence. Never publish or quote it.",
        object(json!({}), &[]),
    );
    add(
        "read_reader_response",
        "Read one letter and its editorial decision by letter ID, or browse letters newest first and get vote counts for a clipping. Omit clipping to browse all letters available to you across editions. A returned positive may_print permits citation as ReaderLetter; keep anonymous letters unsigned. Pass votes=true for paged vote totals. Use next_before as before for the next page.",
        object(
            json!({"letter":uuid,"clipping":uuid,"before":uuid,"votes":boolean}),
            &[],
        ),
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
        "Read and act on the letters you choose. Each reason is private. paper and desk adopt cumulative instructions and need the previous lesson ID when replacing an active memo. reinforce links a standing lesson by its ID or its source letter ID (including an earlier decision in this batch). investigate opens a factual dispute. file retains a letter without adopting it.",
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
        "Search recorded public events by time, coordinates, player, alliance or text. Try harvest or salvage for debris observations (changes cannot identify the collector), combat for the public daily battle ledger, or shipbuilding for first_ship. Reopen a citation by id; cite the returned Observation.",
        evidence,
    );
    add(
        "search_newsroom",
        "Find attributable tips, disputes, notes, interviews, replies, classifieds, display ads, story files and clippings. Search text also matches IDs and coordinates. Use next_before as before for another page of results.",
        object(
            json!({"text":text,"kind":kind,"since":int,"until":int,"limit":int,"before":uuid}),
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
        "See bylines, beats, personnel changes and staff identifiers. Use next_before as before for earlier hires.",
        object(json!({"before":uuid}), &[]),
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
            json!({"story":uuid,"revision":int,"title":text,"handoff":text,"closed":boolean,"sources":sources(false)}),
            &["story", "revision", "title", "handoff", "closed", "sources"],
        ),
    );
    add(
        "create_note",
        "Write a newsroom notebook entry. Other staff can read it.",
        object(
            json!({"story":uuid,"body":text,"sources":sources(false)}),
            &["body", "sources"],
        ),
    );
    add(
        "update_note",
        "Revise your own notebook entry with optimistic concurrency.",
        object(
            json!({"note":uuid,"revision":int,"body":text,"sources":sources(false)}),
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
        "Send a request for comment to a real player's inbox. Check the records and the whole paper's outreach first. Ask only if their perspective could change your story. Leave an unanswered request alone. Ask at most one follow-up, only if their reply opens a new point. Respect refusals. The press supplies your byline, deadline and on-record terms. Replies wake the desk automatically.",
        object(
            json!({"story":uuid,"player":uuid,"question":{
                "type":"string",
                "description":include_str!("interview.md").trim()
            }}),
            &["story", "player", "question"],
        ),
    );
    add(
        "set_brief",
        "Set or revise the shared editorial brief. Use commission for individual assignments.",
        object(json!({"brief":text}), &["brief"]),
    );
    add(
        "file_story",
        "Send a sourced draft to the editor immediately. You can file multiple pieces on one assignment. Use line breaks for paragraphs. Use natural attribution in prose. Put verified record kinds and IDs only in structured sources, quotes and corrects. Supply exact reply text for every direct quote. For a correction supply the original clipping ID. For a cleared archive photo write a short, funny caption in your own voice and separate literal alt text.",
        object(
            json!({
                "section":text,"headline":text,"dek":text,"body":text,"image":image,"corrects":uuid,"sources":sources(true),"quotes":array(quote.clone())
            }),
            &["section", "headline", "body", "sources", "quotes"],
        ),
    );
    add(
        "edit_copy",
        "Revise any unpublished filing. Read list_copy for id and revision. Include replacement fields, adding citations or an exact quote when needed. Null image or corrects clears that field. Original authorship stays on record.",
        object(
            json!({"id":uuid,"revision":int,"section":text,"headline":text,"dek":text,"body":text,"sources":sources(true),"quotes":array(quote.clone()),"image":{"anyOf":[image,{"type":"null"}]},"corrects":{"type":["string","null"]}}),
            &["id", "revision"],
        ),
    );
    add(
        "select_for_edition",
        "Save the current edition in reading order, lead first. Use any number of draft IDs; an empty lineup yields a missed issue at deadline. You may revise the lineup whenever new copy arrives. Optionally change the masthead or supply displayed figures.",
        object(
            json!({"articles":array(uuid.clone()),"masthead":text,"figures":array(object(json!({"label":text,"value":text}),&["label","value"]))}),
            &["articles"],
        ),
    );
    add(
        "dismiss_staff",
        "Dismiss a reporter for an editorial decision, record the reason and hire a named successor on the same desk. Old bylines stand. An editable personnel draft is returned as notice_copy. Put it in the lineup if the announcement belongs in print. Supply public_reason and a reader-facing replacement_bio. Give the successor a fresh assignment. Keep private deliberations in reason and operating instructions in replacement_persona.",
        object(
            json!({"staff":uuid,"reason":text,"replacement_byline":text,"replacement_persona":text,"replacement_bio":text,"public_reason":text,"assignment":text}),
            &[
                "staff",
                "reason",
                "replacement_byline",
                "replacement_persona",
                "replacement_bio",
                "public_reason",
                "assignment",
            ],
        ),
    );
    add(
        "commission",
        "Give an active staff member a fresh assignment, immediately or at a chosen future time.",
        object(
            json!({"staff":uuid,"assignment":text,"at_ms":int,"investigation":boolean}),
            &["staff", "assignment"],
        ),
    );
    add(
        "hire_staff",
        "Open a new reporter desk and hire a writer with a distinct name, beat, and first assignment.",
        object(
            json!({"desk":text,"byline":text,"persona":text,"assignment":text}),
            &["desk", "byline", "persona", "assignment"],
        ),
    );
    add(
        "read_staff_work",
        "Read one staff member's assignments, filings, and their placement in an edition. Pass next_before as before_deadline to read the preceding edition.",
        object(json!({"staff":uuid,"before_deadline":int}), &["staff"]),
    );
    add(
        "schedule_wake",
        "Choose when to return to a lead, including in a future edition. Supply an editorial UTC timestamp in milliseconds and your next assignment.",
        object(
            json!({"assignment":text,"at_ms":int}),
            &["assignment", "at_ms"],
        ),
    );
    add(
        "manage_art",
        "For the running issue, pass articles in need of commissioned artwork (empty for none). For a previously printed clipping, inspect its art, resume an unfinished job, or replace caption or alt on a finished illustration.",
        object(
            json!({"articles":array(uuid.clone()),"clipping":uuid,"resume":boolean,"caption":text,"alt":text}),
            &[],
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

    #[test]
    fn every_active_desk_requests_comments_with_automatic_inbox_delivery() {
        for purpose in ["report", "followup", "brief", "edit", "feedback"] {
            let tools = tools(purpose);
            assert!(!tools.iter().any(|t| t["name"] == "await_comment"));
            let ask = tools
                .iter()
                .find(|t| t["name"] == "request_comment")
                .unwrap();
            assert!(ask["description"].as_str().unwrap().contains("inbox"));
            let question = &ask["inputSchema"]["properties"]["question"];
            assert_eq!(question["type"], "string");
            assert_eq!(question["description"], include_str!("interview.md").trim());
        }
    }
}
