use crate::*;
use orbit_engine::ReportId;
use serde::{Deserialize, Serialize};

/// IDs identify the list already displayed by the caller, never a history scan.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportsReadRequest {
    pub context: QueryContext,
    pub reports: Vec<ReportId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportsReadResult {
    pub binding: Binding,
    pub request_id: uuid::Uuid,
    pub viewer_revision: String,
    pub items: Vec<ReportHeader4>,
}

/// Each target is pinned to the row that was displayed at submission.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum InboxReadTarget {
    ReadReport {
        report: ReportId,
    },
    Read {
        player: PlayerId,
        message: uuid::Uuid,
    },
    ReadCircular {
        circular: uuid::Uuid,
    },
    ReadApplication {
        application: uuid::Uuid,
    },
    ReadPressNotice {
        notice: uuid::Uuid,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InboxReadRequest {
    pub context: QueryContext,
    pub targets: Vec<InboxReadTarget>,
}

impl ReportsReadRequest {
    pub fn valid_size(&self) -> bool {
        (1..=10_000).contains(&self.reports.len())
    }
}

impl<S: GameStore> GameService<S> {
    pub async fn mark_inbox_read(
        &self,
        principal: Principal,
        request: InboxReadRequest,
    ) -> Result<ReportsReadResult, ServiceError> {
        Self::principal(principal, request.context.binding)?;
        if !(1..=10_000).contains(&request.targets.len()) {
            return Err(ServiceError::Malformed);
        }
        self.store
            .mark_inbox_read(request)
            .await
            .map_err(Into::into)
    }

    pub async fn mark_reports_read(
        &self,
        principal: Principal,
        request: ReportsReadRequest,
    ) -> Result<ReportsReadResult, ServiceError> {
        Self::principal(principal, request.context.binding)?;
        if !request.valid_size() {
            return Err(ServiceError::Malformed);
        }
        self.store
            .mark_reports_read(request)
            .await
            .map_err(Into::into)
    }
}
