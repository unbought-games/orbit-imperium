use crate::*;
pub use orbit_engine::alliances::presentation::*;
pub use orbit_engine::alliances::{
    AllianceAction, AlliancePermission, AllianceRecruitment, AllianceWar, RecruitmentActivity,
    RecruitmentExperience, RecruitmentProfile, WarAlliance,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicAlliancePresentation {
    pub schema_version: u16,
    pub identity: AllianceVisualIdentity,
    pub template_id: String,
    pub document: AllianceTemplateDocument,
}
impl From<&AlliancePresentation> for PublicAlliancePresentation {
    fn from(p: &AlliancePresentation) -> Self {
        let supported = known_template(&p.active_template)
            && p.templates
                .get(&p.active_template)
                .is_none_or(|d| d.schema_version == 1);
        let id = if supported {
            p.active_template.clone()
        } else {
            "flagship".into()
        };
        Self {
            schema_version: 1,
            identity: p.identity.clone(),
            document: if supported {
                p.templates.get(&id).cloned().unwrap_or_default()
            } else {
                Default::default()
            },
            template_id: id,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemberAlliancePresentation {
    pub public: PublicAlliancePresentation,
    pub hall: AllianceHall,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub editor: Option<AlliancePresentation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceIdentity {
    // Only a current display observation carries the viewer's relationship.
    // Never persist it as part of a historical or shared alliance identity.
    #[serde(skip)]
    pub war_with_viewer: Option<orbit_engine::WarWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_identity: Option<AllianceVisualIdentity>,
    pub id: Uuid,
    pub universe: UniverseId,
    pub tag: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceScore {
    pub rank: u64,
    pub points: String,
    pub average_points: String,
    pub previous_rank: Option<u64>,
    pub baseline_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceSummary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_identity: Option<AllianceVisualIdentity>,
    pub id: Uuid,
    pub universe: UniverseId,
    pub tag: String,
    pub name: String,
    pub member_count: u64,
    pub recruitment: AllianceRecruitment,
    #[serde(default)]
    pub recruitment_profile: RecruitmentProfile,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ranking: Option<AllianceScore>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceRole {
    pub id: Uuid,
    pub name: String,
    pub permissions: Vec<AlliancePermission>,
    pub grantable_permissions: Vec<AlliancePermission>,
    pub is_default: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceMember {
    pub player: PlayerId,
    pub username: String,
    pub joined_at: i64,
    pub roles: Vec<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceApplication {
    pub id: Uuid,
    pub alliance: Uuid,
    pub alliance_tag: String,
    pub player: PlayerId,
    pub username: String,
    pub text: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlliancePost {
    pub id: Uuid,
    pub author: PlayerId,
    pub author_name: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub pinned: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceAuditSubject {
    pub kind: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceAudit {
    pub id: Uuid,
    pub actor: PlayerId,
    pub actor_name: String,
    pub action: String,
    pub at: i64,
    pub target: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<AllianceAuditSubject>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceDetail {
    #[serde(default)]
    pub wars: Vec<AllianceWar>,
    #[serde(default)]
    pub war_departure_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<MemberAlliancePresentation>,
    pub summary: AllianceSummary,
    pub public_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invitation: Option<Option<Uuid>>,
    pub revision: u64,
    pub leader: PlayerId,
    pub permissions: Vec<AlliancePermission>,
    pub grantable_permissions: Vec<AlliancePermission>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<AllianceRole>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<AllianceMember>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applications: Option<Vec<AllianceApplication>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub posts: Option<Vec<AlliancePost>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_post_before: Option<Option<Uuid>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audit: Option<Vec<AllianceAudit>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicAlliance {
    #[serde(default)]
    pub wars: Vec<AllianceWar>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<PublicAlliancePresentation>,
    pub summary: AllianceSummary,
    pub public_text: String,
    pub universe_name: String,
    pub enrollment_open: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecruitmentSearch {
    pub search: String,
    pub language: Option<String>,
    pub beginners: Option<RecruitmentExperience>,
    pub activity: Option<RecruitmentActivity>,
    pub offset: u64,
}
impl RecruitmentSearch {
    pub fn validate(&self) -> Result<(), StoreError> {
        if self.search.chars().count() > 48 || self.offset > i64::MAX as u64 {
            return Err(StoreError::Conflict);
        }
        RecruitmentProfile {
            languages: self.language.clone().map(|s| vec![s]),
            ..Default::default()
        }
        .validate()
        .map_err(|_| StoreError::Conflict)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecruitmentDirectory {
    pub alliances: Vec<PublicAlliance>,
    pub total: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum AllianceQuery {
    Wars,
    Directory {
        search: String,
        offset: u64,
        #[serde(default)]
        recruiting_only: bool,
        language: Option<String>,
        beginners: Option<RecruitmentExperience>,
        activity: Option<RecruitmentActivity>,
    },
    Mine,
    Detail {
        alliance: Uuid,
        post_before: Option<Uuid>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceQueryRequest {
    pub context: QueryContext,
    pub query: AllianceQuery,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceView {
    #[serde(default)]
    pub wars: Vec<AllianceWar>,
    pub binding: Binding,
    pub request_id: Uuid,
    pub sampled_at: i64,
    pub directory: Vec<AllianceSummary>,
    pub directory_count: u64,
    pub alliance: Option<AllianceDetail>,
    pub applications: Vec<AllianceApplication>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceCommandRequest {
    pub context: QueryContext,
    pub command_id: Uuid,
    pub expected_revision: Option<u64>,
    pub action: AllianceAction,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceCommandResult {
    pub command_id: Uuid,
    pub alliance: Option<Uuid>,
    pub revision: Option<u64>,
}

impl<S: GameStore> GameService<S> {
    pub async fn alliance_query(
        &self,
        p: Principal,
        q: AllianceQueryRequest,
    ) -> Result<AllianceView, ServiceError> {
        Self::principal(p, q.context.binding)?;
        self.store.bot_observe(q.context.binding).await?;
        self.store.alliance_query(q).await.map_err(Into::into)
    }
    pub async fn alliance_command(
        &self,
        p: Principal,
        q: AllianceCommandRequest,
    ) -> Result<AllianceCommandResult, ServiceError> {
        Self::principal(p, q.context.binding)?;
        self.store.alliance_command(q).await.map_err(Into::into)
    }
    pub async fn recruitment_directory(
        &self,
        universe: UniverseId,
        query: RecruitmentSearch,
    ) -> Result<RecruitmentDirectory, ServiceError> {
        query.validate().map_err(ServiceError::from)?;
        self.store
            .recruitment_directory(universe, query)
            .await
            .map_err(Into::into)
    }
    pub async fn alliance_invitation(
        &self,
        universe: UniverseId,
        token: Uuid,
    ) -> Result<PublicAlliance, ServiceError> {
        self.store
            .alliance_invitation(universe, token)
            .await
            .map_err(Into::into)
    }
    pub async fn public_alliance(
        &self,
        universe: UniverseId,
        alliance: Uuid,
    ) -> Result<PublicAlliance, ServiceError> {
        self.store
            .public_alliance(universe, alliance)
            .await
            .map_err(Into::into)
    }
}

mod projection;
pub use projection::*;
