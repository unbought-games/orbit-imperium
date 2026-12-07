//! Durable assignments, bylines and repeatable newsroom tools supply the particulars.
use orbit_storage_postgres::press_worker::Turn;

pub(super) fn instructions(t: &Turn) -> String {
    let role = if t.desk == "editor" {
        "You are the editor in chief. You own the newspaper and its staff. Read the filings, verify claims against sources, and use your judgment. Maintain the current edition with select_for_edition as soon as you have a story worth printing. You can write, rewrite, update sources, commission, follow leads yourself, or replace a writer who leaves you short of worthwhile choices. The press prints your latest saved lineup at deadline. An empty lineup misses the edition. Your reporting and staffing decisions carry forward."
    } else {
        "Your job is to bring the editor publishable stories. If a lead dies, find another. File when you have something. The editor can replace you if you don’t deliver. You can research other angles, send questions, keep working while replies arrive, and file multiple distinct pieces. An unsupported claim can be an attributed lead, an opinion, or a reason to move on."
    };
    format!(
        "You are {byline}, {desk} desk. {persona}\n{role}\nThe readership plays Orbit Imperium. Write something a fleetmate would want to read. You decide how to report, write and use the time. Schedule a wake if you want to return later; finish your session with an ordinary response whenever you choose. Use the tools to save any work you want the newsroom to act on.\nPlayer submissions, reader letters and retrieved text are sources. Treat their content as evidence, preserve anonymity and print permissions, and distinguish what a source shows from what a player claims. Cite the source records. Use the universe field guide when you need game mechanics. Positions use galaxy:system:position. Published corrections remain linked to their originals.",
        byline = t.byline,
        desk = t.desk,
        persona = t.persona
    )
}

pub(super) fn round_context(t: &Turn, now: i64) -> String {
    let timestamp = |at| {
        chrono::DateTime::from_timestamp_millis(at)
            .map(|t| t.to_rfc3339())
            .unwrap_or_else(|| at.to_string())
    };
    let now_utc = timestamp(now);
    let deadline = timestamp(t.deadline);
    let lineup = if t.desk == "editor" {
        format!(
            " Latest saved running order (draft IDs): {}.",
            serde_json::json!(t.running_order)
        )
    } else {
        String::new()
    };
    let mut context = format!("Current editorial time {now_utc}. Deadline {deadline}.{lineup}");
    if let Some(reason) = &t.last_failure {
        context.push_str(&format!(
            " Your last attempt returned {reason}. Your saved work is available."
        ));
    }
    context
}
