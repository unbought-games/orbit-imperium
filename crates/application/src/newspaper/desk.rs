//! Trusted worker calls on PgStore: press_desk(universe, epoch, staff, command_id, action),
//! press_search(universe, epoch, filter), press_record(universe, epoch, kind, id),
//! publish_press_edition(universe, epoch, closes_at, draft). All times are Unix ms.
use super::*;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeskSearch {
    pub text: Option<String>,
    pub kind: Option<DeskKind>,
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub limit: Option<u32>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum DeskKind {
    Tip,
    Dispute,
    Story,
    Note,
    Interview,
    Reply,
    Clipping,
    Ad,
}
impl DeskKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tip => "Tip",
            Self::Dispute => "Dispute",
            Self::Story => "Story",
            Self::Note => "Note",
            Self::Interview => "Interview",
            Self::Reply => "Reply",
            Self::Clipping => "Clipping",
            Self::Ad => "Ad",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeskRecord {
    pub id: Uuid,
    pub kind: DeskKind,
    pub at: i64,
    pub revision: i64,
    pub data: serde_json::Value,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRef {
    pub kind: String,
    pub id: Uuid,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum DeskAction {
    OpenStory {
        title: String,
        handoff: String,
    },
    ReviseStory {
        story: Uuid,
        revision: i64,
        title: String,
        handoff: String,
        closed: bool,
        sources: Vec<SourceRef>,
    },
    WriteNote {
        story: Option<Uuid>,
        body: String,
        sources: Vec<SourceRef>,
    },
    EditNote {
        note: Uuid,
        revision: i64,
        body: String,
        sources: Vec<SourceRef>,
    },
    DeleteNote {
        note: Uuid,
        revision: i64,
    },
    Ask {
        story: Uuid,
        player: PlayerId,
        byline: String,
        question: String,
        deadline: i64,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleDraft {
    /// Set from the filing turn by the publisher. Model-authored JSON cannot supply a staff identity.
    #[serde(skip)]
    pub author_id: Option<Uuid>,
    pub byline: String,
    pub section: String,
    pub headline: String,
    #[serde(default)]
    pub dek: String,
    pub body: String,
    pub image: Option<PressImage>,
    pub corrects: Option<Uuid>,
    #[serde(default)]
    pub sources: Vec<SourceRef>,
    #[serde(default)]
    pub quotes: Vec<QuotedReply>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuotedReply {
    pub reply: Uuid,
    pub text: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditionDraft {
    pub masthead: String,
    pub articles: Vec<ArticleDraft>,
    #[serde(default)]
    pub figures: Vec<PressFigure>,
}
