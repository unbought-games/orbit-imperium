//! A disposable, in-memory slice of one authorized release. No database URLs,
//! paths, extensions, ambient clocks or operator-defined SQL enter this scope.
use super::*;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{Connection, limits::Limit, params, types::ValueRef};
use serde_json::json;

#[derive(sqlx::FromRow)]
pub(super) struct Event {
    id: Uuid,
    kind: String,
    at_ms: i64,
    player: Option<Uuid>,
    flight: Option<Uuid>,
    place: Option<String>,
    tip: Option<Uuid>,
    detail: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(super) struct Player {
    id: Uuid,
    name: Option<String>,
    bot: bool,
    retired: bool,
}

fn authorize(ctx: AuthContext<'_>) -> Authorization {
    let ok = match ctx.action {
        AuthAction::Select
        | AuthAction::Read {
            table_name: "events" | "players" | "json_each",
            ..
        } => true,
        AuthAction::Function { function_name } => matches!(
            function_name.to_ascii_lowercase().as_str(),
            "count"
                | "sum"
                | "min"
                | "max"
                | "avg"
                | "total"
                | "round"
                | "abs"
                | "nullif"
                | "coalesce"
                | "ifnull"
                | "length"
                | "lower"
                | "upper"
                | "trim"
                | "substr"
                | "like"
                | "glob"
                | "instr"
                | "replace"
                | "typeof"
                | "json_extract"
                | "json_type"
                | "json_array_length"
                | "->"
                | "->>"
                | "row_number"
                | "rank"
                | "dense_rank"
                | "lag"
                | "lead"
                | "first_value"
                | "last_value"
                | "group_concat"
        ),
        _ => false,
    };
    if ok {
        Authorization::Allow
    } else {
        Authorization::Deny
    }
}

pub(super) fn run(
    sql: &str,
    events: Vec<Event>,
    players: Vec<Player>,
) -> Result<Value, StoreError> {
    if events.len() > 20_000 || events.iter().any(|e| e.detail.is_none()) {
        return Err(StoreError::PressFiling("Narrow the input with kinds, from_ms, until_ms, place, player or flight before running SQL. The slice exceeds 20,000 events or 12 MiB.".into()));
    }
    if sql.len() > 4096 || sql.trim().trim_end_matches(';').contains(';') {
        return Err(StoreError::PressFiling(
            "Provide one SQLite SELECT up to 4096 bytes.".into(),
        ));
    }
    if players.len() > 10000 {
        return Err(StoreError::PressFiling(
            "This roster exceeds 10,000 players.".into(),
        ));
    }
    let mut db = Connection::open_in_memory().map_err(|_| StoreError::CorruptData)?;
    populate(&mut db, events, players).map_err(|_| StoreError::CorruptData)?;
    select(&db, sql).map_err(|e| {
        StoreError::PressFiling(format!(
            "Read-only SQLite SELECT failed ({e}). Narrow your query or use empty sql for help."
        ))
    })
}

fn populate(db: &mut Connection, events: Vec<Event>, players: Vec<Player>) -> rusqlite::Result<()> {
    // SQLite is used only for this analysis sandbox in Orbit. Its heap cap is
    // process-wide; concurrent sorts must share the same upper bound.
    db.query_row("PRAGMA hard_heap_limit=100663296", [], |_| Ok(()))?;
    db.execute_batch(
        "PRAGMA temp_store=MEMORY;
        CREATE TABLE events(id TEXT PRIMARY KEY,kind TEXT,at_ms INTEGER,player TEXT,flight TEXT,
        place TEXT,tip TEXT,facts TEXT,utc TEXT);
        CREATE TABLE players(id TEXT PRIMARY KEY,name TEXT,bot INTEGER,retired INTEGER);
        CREATE INDEX by_flight ON events(flight);
        CREATE INDEX by_player ON events(player,at_ms);
        CREATE INDEX by_place ON events(place,at_ms);
        CREATE INDEX by_kind ON events(kind,at_ms);",
    )?;
    let tx = db.transaction()?;
    {
        let mut roster = tx.prepare("INSERT INTO players VALUES (?,?,?,?)")?;
        for p in players {
            roster.execute(params![p.id.to_string(), p.name, p.bot, p.retired])?;
        }
        let mut insert = tx.prepare("INSERT INTO events VALUES (?,?,?,?,?,?,?,?,?)")?;
        for e in events {
            insert.execute(params![
                e.id.to_string(),
                e.kind,
                e.at_ms,
                e.player.map(|id| id.to_string()),
                e.flight.map(|id| id.to_string()),
                e.place,
                e.tip.map(|id| id.to_string()),
                e.detail,
                chrono::DateTime::from_timestamp_millis(e.at_ms)
                    .map(|t| t.format("%Y-%m-%d %H:%M:%S%.3f UTC").to_string())
            ])?;
        }
    }
    tx.commit()?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF;")?;
    for (limit, max) in [
        (Limit::SQLITE_LIMIT_LENGTH, 131072),
        (Limit::SQLITE_LIMIT_COLUMN, 32),
        (Limit::SQLITE_LIMIT_EXPR_DEPTH, 32),
        (Limit::SQLITE_LIMIT_COMPOUND_SELECT, 4),
        (Limit::SQLITE_LIMIT_VDBE_OP, 16384),
        (Limit::SQLITE_LIMIT_LIKE_PATTERN_LENGTH, 100),
        (Limit::SQLITE_LIMIT_ATTACHED, 0),
        (Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 0),
    ] {
        db.set_limit(limit, max);
    }
    let mut ticks = 0;
    db.progress_handler(
        1000,
        Some(move || {
            ticks += 1;
            ticks > 2_000
        }),
    );
    // Connect SQLite's built-in JSON iterator before locking out schema writes.
    db.prepare("SELECT value FROM json_each('[]')")?;
    db.authorizer(Some(authorize));
    Ok(())
}

fn select(db: &Connection, sql: &str) -> rusqlite::Result<Value> {
    let mut stmt = db.prepare(sql)?;
    if !stmt.readonly() {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let columns: Vec<_> = stmt.column_names().into_iter().map(str::to_owned).collect();
    let mut rows = stmt.query([])?;
    let mut result = Vec::new();
    let mut bytes = 0;
    let mut truncated = false;
    while let Some(row) = rows.next()? {
        let mut values = Vec::new();
        for i in 0..columns.len() {
            let value = match row.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(n) => json!(n),
                ValueRef::Text(text) => json!(String::from_utf8_lossy(text)),
                ValueRef::Blob(_) => return Err(rusqlite::Error::InvalidQuery),
            };
            values.push(value);
        }
        bytes += json!(values).to_string().len();
        if bytes > 32768 || result.len() == 100 {
            truncated = true;
            break;
        }
        result.push(values);
    }
    Ok(json!({"columns":columns,"rows":result,"truncated":truncated}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn analysis_is_limited_to_the_supplied_projection() {
        let event = Event {
            id: Uuid::nil(),
            kind: "Launch".into(),
            at_ms: 12,
            player: None,
            flight: None,
            place: Some("1:2:3".into()),
            tip: None,
            detail: Some(r#"{"mission":"Harvest"}"#.into()),
        };
        let result = run(
            "SELECT facts->>'mission',count(*) FROM events GROUP BY 1",
            vec![event],
            vec![],
        )
        .unwrap();
        assert_eq!(result["rows"], json!([["Harvest", 1]]));
        for sql in [
            "PRAGMA database_list",
            "ATTACH ':memory:' AS other",
            "DELETE FROM events",
            "SELECT * FROM press_records",
            "SELECT * FROM sqlite_schema",
            "SELECT load_extension('x')",
            "SELECT randomblob(99999999)",
            "SELECT 1; SELECT 2",
            "SELECT datetime('now')",
        ] {
            assert!(run(sql, vec![], vec![]).is_err(), "{sql}");
        }
    }
}
