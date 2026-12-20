//! Universe newspaper wire contracts. The public endpoints return only printed copy.
//! GET /v1/public/universes/{id}/newspaper/editions?before=<number>&limit=20
//! GET /v1/public/universes/{id}/newspaper/editions/{edition} (UUID)
//! GET /v1/public/universes/{id}/newspaper/clippings/{clipping} (UUID)
//! POST /v1/universes/{id}/newspaper/query and /commands use the authenticated binding.
use crate::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod copy;
pub use copy::{PressMention, press_inline_text, press_names, press_text};
mod authors;
pub use authors::*;
mod attachment;
pub use attachment::press_report_attachment;
mod desk;
pub use desk::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressQueryRequest {
    pub context: QueryContext,
    pub query: PressQuery,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum PressQuery {
    Desk {},
    ArticleFeedback { clipping: Uuid },
    Inbox { before: Option<i64> },
    PreviewReport { report: Uuid, anonymous: bool },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressCommandRequest {
    pub context: QueryContext,
    pub command_id: Uuid,
    pub action: PressAction,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum PressAction {
    SetArticleVote {
        clipping: Uuid,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        vote: Option<ArticleVote>,
    },
    WriteToEditor {
        clipping: Uuid,
        body: String,
        anonymous: bool,
        passage: Option<String>,
        #[serde(default)]
        may_print: bool,
    },
    SubmitTip {
        body: String,
        anonymous: bool,
        context: Option<String>,
        report: Option<Uuid>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        share_appearance: bool,
    },
    Dispute {
        clipping: Uuid,
        body: String,
        anonymous: bool,
        report: Option<Uuid>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        share_appearance: bool,
    },
    PlaceAd {
        closes_at: i64,
        kind: AdKind,
        headline: String,
        body: String,
        artwork: Option<String>,
        clipping: Option<Uuid>,
    },
    WithdrawAd {
        closes_at: i64,
    },
    Reply {
        interview: Uuid,
        body: String,
    },
    Respond {
        interview: Uuid,
        body: String,
        on_record: bool,
    },
    Decline {
        interview: Uuid,
    },
    MutePress {
        muted: bool,
    },
    WriteToAuthor {
        clipping: Uuid,
        body: String,
    },
    ReadNotice {
        notice: Uuid,
    },
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ArticleVote {
    Up,
    Down,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum AdKind {
    Classified,
    Display,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PressReceipt {
    pub command_id: Uuid,
    pub id: Uuid,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PressView {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<PressMention>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_message_author: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vote: Option<ArticleVote>,
    pub closes_at: i64,
    pub placement: Option<PrintedAd>,
    pub notices: Vec<PressNotice>,
    pub next_before: Option<i64>,
    pub unread: i64,
    pub attachment: Option<PressAttachment>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PressAttachment {
    pub observed_at: i64,
    pub payload: serde_json::Value,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PressNotice {
    pub id: Uuid,
    pub sequence: i64,
    pub created_at: i64,
    pub read: bool,
    #[serde(flatten)]
    pub content: NoticeContent,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum NoticeContent {
    Interview {
        interview: Uuid,
        byline: String,
        question: String,
        deadline: i64,
        replies: Vec<PressReply>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        author_id: Option<Uuid>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clipping: Option<Uuid>,
        #[serde(default)]
        personal: bool,
        #[serde(default)]
        from_player: bool,
        #[serde(default)]
        declined: bool,
        #[serde(default)]
        muted: bool,
    },
    Edition {
        edition: Uuid,
        headline: String,
    },
    Clipping {
        edition: Uuid,
        clipping: Uuid,
        headline: String,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PressReply {
    #[serde(default)]
    pub personal: bool,
    #[serde(default)]
    pub from_writer: bool,
    pub id: Uuid,
    pub sent_at: i64,
    pub body: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrintedAd {
    pub id: Uuid,
    pub author: PlayerId,
    pub author_name: String,
    pub kind: AdKind,
    pub headline: String,
    pub body: String,
    pub artwork: Option<String>,
    pub clipping: Option<Uuid>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EditionSummary {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rehearsal: bool,
    pub id: Uuid,
    pub number: i64,
    pub published_at: i64,
    pub masthead: String,
    pub headline: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EditionPage {
    pub editions: Vec<EditionSummary>,
    pub next_before: Option<i64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrintedEdition {
    #[serde(flatten)]
    pub summary: EditionSummary,
    pub articles: Vec<Clipping>,
    pub ads: Vec<PrintedAd>,
    pub figures: Vec<PressFigure>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clipping {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<PressMention>,
    pub id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_id: Option<Uuid>,
    pub edition: Uuid,
    pub byline: String,
    pub section: String,
    pub headline: String,
    pub dek: String,
    pub body: String,
    pub image: Option<PressImage>,
    pub corrects: Option<Uuid>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressImage {
    pub src: String,
    pub alt: String,
    pub caption: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressFigure {
    pub label: String,
    pub value: String,
}
pub const PRESS_DAY_MS: i64 = 86_400_000;
pub fn next_press_time(at: i64) -> i64 {
    // Unix day zero was Thursday. The cutoff belongs to the issue closing
    // at noon, while the next placement after close belongs to a later slot.
    let mut day = (at - PRESS_DAY_MS / 2).div_euclid(PRESS_DAY_MS) + 1;
    while !matches!(day.rem_euclid(7), 0 | 2 | 5) {
        day += 1;
    }
    day * PRESS_DAY_MS + PRESS_DAY_MS / 2
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SectionArticle {
    pub id: Uuid,
    pub edition: Uuid,
    pub edition_number: i64,
    pub published_at: i64,
    pub headline: String,
    pub byline: String,
    pub section: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SectionArticlePage {
    pub items: Vec<SectionArticle>,
    pub next_before: Option<Uuid>,
}

#[derive(Clone, Debug)]
pub enum PublicPressQuery {
    Editions {
        before: Option<i64>,
        limit: u32,
    },
    SectionArticles {
        section: String,
        before: Option<Uuid>,
        limit: u32,
    },
    Edition(Uuid),
    Clipping(Uuid),
    Corrections(Uuid),
    Authors {
        before: Option<Uuid>,
        limit: u32,
    },
    Author {
        id: Uuid,
        before: Option<Uuid>,
        limit: u32,
    },
}
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum PublicPressView {
    Editions(EditionPage),
    SectionArticles(SectionArticlePage),
    Edition(PrintedEdition),
    Clipping(Clipping),
    Corrections(Vec<ClippingCorrection>),
    Authors(AuthorDirectory),
    Author(AuthorProfile),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClippingCorrection {
    pub id: Uuid,
    pub headline: String,
}

impl<S: GameStore> GameService<S> {
    pub async fn press_public(
        &self,
        u: UniverseId,
        q: PublicPressQuery,
    ) -> Result<PublicPressView, ServiceError> {
        self.store.press_public(u, q).await.map_err(Into::into)
    }
    pub async fn press_query(
        &self,
        p: Principal,
        q: PressQueryRequest,
    ) -> Result<PressView, ServiceError> {
        Self::principal(p, q.context.binding)?;
        self.store.bot_observe(q.context.binding).await?;
        self.store.press_query(q).await.map_err(Into::into)
    }
    pub async fn press_command(
        &self,
        p: Principal,
        q: PressCommandRequest,
    ) -> Result<PressReceipt, ServiceError> {
        Self::principal(p, q.context.binding)?;
        self.store.press_command(q).await.map_err(Into::into)
    }
}

/// Cleared public illustrations available to advertisers and the newsroom.
pub const NEWSPAPER_ART: &[&str] = &[
    "/art/debris/debris-large.webp",
    "/art/debris/debris-medium.webp",
    "/art/atlas/moon-01-640.webp",
    "/art/atlas/planet-01-640.webp",
    "/art/atlas/objects/battleship-640.webp",
    "/art/atlas/objects/recycler-640.webp",
    "/art/atlas/objects/large-cargo-640.webp",
    "/art/atlas/objects/espionage-probe-640.webp",
    "/art/atlas/objects/intergalactic-research-network-640.webp",
];
pub fn newspaper_symbol_art(symbol: &str) -> Option<String> {
    static PATHS: std::sync::LazyLock<std::collections::BTreeMap<String, String>> =
        std::sync::LazyLock::new(|| {
            InsigniaCatalog::default()
                .symbols()
                .iter()
                .map(|s| (s.id.clone(), s.asset_url()))
                .collect()
        });
    PATHS.get(symbol).cloned()
}
pub fn newspaper_alliance_media(path: &str) -> Option<(Uuid, Uuid)> {
    let rest = path.strip_prefix("/v1/universes/")?;
    let (u, m) = rest.split_once("/alliance-media/")?;
    let pair = (Uuid::parse_str(u).ok()?, Uuid::parse_str(m).ok()?);
    (u == pair.0.to_string() && m == pair.1.to_string()).then_some(pair)
}
pub fn newspaper_art_path(path: &str) -> bool {
    if NEWSPAPER_ART.contains(&path) || newspaper_alliance_media(path).is_some() {
        return true;
    }
    path.strip_prefix("/v1/media/insignias/")
        .and_then(|s| s.split_once('/'))
        .and_then(|(name, _)| newspaper_symbol_art(name))
        .as_deref()
        == Some(path)
}
