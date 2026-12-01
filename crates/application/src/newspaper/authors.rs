//! GET /v1/public/universes/{universe}/newspaper/authors[/{author}].
//! Both lists use an optional exclusive UUID `before` cursor and `limit` (default 24, maximum 100).
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthorLink {
    pub id: Uuid,
    pub byline: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PressAuthor {
    pub id: Uuid,
    pub byline: String,
    pub desk: String,
    pub bio: String,
    /// staff, desk (a house byline), or archive (historical unaffiliated byline).
    pub kind: String,
    pub hired_at: Option<i64>,
    pub dismissed_at: Option<i64>,
    pub dismissal_reason: Option<String>,
    pub personnel_clipping: Option<Uuid>,
    pub predecessor: Option<AuthorLink>,
    pub successor: Option<AuthorLink>,
    pub article_count: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthorArticle {
    pub id: Uuid,
    pub edition: Uuid,
    pub published_at: i64,
    pub headline: String,
    pub section: String,
    pub dek: String,
    pub corrects: Option<Uuid>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthorDirectory {
    pub authors: Vec<PressAuthor>,
    pub next_before: Option<Uuid>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthorProfile {
    pub author: PressAuthor,
    pub articles: Vec<AuthorArticle>,
    pub next_before: Option<Uuid>,
}
