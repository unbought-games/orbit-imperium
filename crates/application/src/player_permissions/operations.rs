use super::{Access, Permission, read, write};
use crate::*;
use orbit_engine::{Command, ManufacturedItem, Mission, QuoteRequest, WorldAction};

/// Keep the exhaustive Rust match and the published list of cases in one declaration.
/// Nested cases delegate to the same classifier used for independent operations.
macro_rules! cases {
    ($name:ident($ty:ty) { $($label:literal: $pattern:pat => $access:expr,)* }
     $(nested { $($nested_label:literal: $nested_pattern:pat => $child:ident($value:expr),)* })?) => {
        pub mod $name {
            use super::*;
            pub const CASES: &[(&str, Access)] = &[
                $(($label, $access),)*
                $($(($nested_label, Access::Cases(stringify!($child))),)*)?
            ];
            pub fn classify(value: &$ty) -> Access {
                match value {
                    $($pattern => const { $access },)*
                    $($($nested_pattern => $child::classify($value),)*)?
                }
            }
        }
    };
}

cases! { mission(Mission) {
    "Transport": Mission::Transport => Access::Requires(&[write("fleet.transport")]),
    "Harvest": Mission::Harvest => Access::Requires(&[write("fleet.harvest")]),
    "Espionage": Mission::Espionage => Access::Requires(&[write("fleet.espionage")]),
    "Attack": Mission::Attack => Access::Requires(&[write("fleet.attack")]),
    "DestroyMoon": Mission::DestroyMoon => Access::Requires(&[write("fleet.destroy_moon")]),
    "Deploy": Mission::Deploy => Access::Requires(&[write("fleet.deploy")]),
    "Colonize": Mission::Colonize => Access::Requires(&[write("fleet.colonize")]),
    "Hold": Mission::Hold => Access::Requires(&[write("fleet.hold")]),
} }

cases! { manufacture(ManufacturedItem) {
    "Ship": ManufacturedItem::Ship(..) => Access::Requires(&[write("manufacturing.ship")]),
    "Defense": ManufacturedItem::Defense(..) => Access::Requires(&[write("manufacturing.defense")]),
    "Missile": ManufacturedItem::Missile(..) => Access::Requires(&[write("manufacturing.missile")]),
} }

cases! { world_action(WorldAction) {
    "JumpShips": WorldAction::JumpShips { .. } => Access::Requires(&[write("fleet.jump")]),
    "SetTutorialPresentation": WorldAction::SetTutorialPresentation { .. } => Access::Requires(&[write("tutorial.set_presentation")]),
    "OpenTutorial": WorldAction::OpenTutorial => Access::Requires(&[write("tutorial.open")]),
    "ReviewProductionSettings": WorldAction::ReviewProductionSettings => Access::Requires(&[write("tutorial.review_production")]),
    "ScanPlanet": WorldAction::ScanPlanet { .. } => Access::Requires(&[write("phalanx.scan")]),
    "RequestEmpireDeletion": WorldAction::RequestEmpireDeletion => Access::Requires(&[write("empire.request_deletion")]),
    "CancelEmpireDeletion": WorldAction::CancelEmpireDeletion => Access::Requires(&[write("empire.cancel_deletion")]),
    "EnterVacation": WorldAction::EnterVacation => Access::Requires(&[write("vacation.enter")]),
    "ExitVacation": WorldAction::ExitVacation => Access::Requires(&[write("vacation.exit")]),
    "CreateAttackGroup": WorldAction::CreateAttackGroup { .. } => Access::Requires(&[write("attack_group.create")]),
    "InviteAttackGroup": WorldAction::InviteAttackGroup { .. } => Access::Requires(&[write("attack_group.invite")]),
    "RevokeAttackGroupInvitation": WorldAction::RevokeAttackGroupInvitation { .. } => Access::Requires(&[write("attack_group.revoke_invitation")]),
    "SupplyHoldingFleet": WorldAction::SupplyHoldingFleet { .. } => Access::Requires(&[write("depot.supply")]),
    "AbandonPlanet": WorldAction::AbandonPlanet { .. } => Access::Requires(&[write("colony.abandon")]),
    "LaunchMissiles": WorldAction::LaunchMissiles { .. } => Access::Requires(&[write("missiles.launch")]),
    "ScrapMissiles": WorldAction::ScrapMissiles { .. } => Access::Requires(&[write("missiles.scrap")]),
    "RenamePlanet": WorldAction::RenamePlanet { .. } => Access::Requires(&[write("body.rename")]),
    "RecordForegroundPresence": WorldAction::RecordForegroundPresence { .. } => Access::Requires(&[write("presence.record")]),
    "RecallMission": WorldAction::RecallMission { .. } => Access::Requires(&[write("fleet.recall")]),
    "MarkReportRead": WorldAction::MarkReportRead { .. } => Access::Requires(&[write("reports.mark_read")]),
    "MarkReportsRead": WorldAction::MarkReportsRead { .. } => Access::Requires(&[write("reports.mark_read")]),
    "SetReportStarred": WorldAction::SetReportStarred { .. } => Access::Requires(&[write("reports.set_starred")]),
    "SetReportsHidden": WorldAction::SetReportsHidden { .. } => Access::Requires(&[write("reports.set_hidden")]),
    "SetReportHidden": WorldAction::SetReportHidden { .. } => Access::Requires(&[write("reports.set_hidden")]),
    "ArchiveReport": WorldAction::ArchiveReport { .. } => Access::Requires(&[write("reports.set_hidden")]),
} nested {
    "LaunchFleet.intent.mission": WorldAction::LaunchFleet { intent, .. } => mission(&intent.mission),
} }

cases! { command(Command) {
    "SetProduction": Command::SetProduction { .. } => Access::Requires(&[write("production.configure")]),
    "StartDemolition": Command::StartDemolition { .. } => Access::Requires(&[write("construction.demolish")]),
    "StartResearch": Command::StartResearch { .. } => Access::Requires(&[write("research.start")]),
    "TrimDevelopmentQueue": Command::TrimDevelopmentQueue { .. } => Access::Requires(&[write("development.trim_queue")]),
    "CancelResearch": Command::CancelResearch { .. } => Access::Requires(&[write("research.cancel")]),
    "LaunchTransport": Command::LaunchTransport { .. } => Access::Requires(&[write("fleet.transport")]),
    "RecallFleet": Command::RecallFleet { .. } => Access::Requires(&[write("fleet.recall")]),
    "StartUpgrade": Command::StartUpgrade { .. } => Access::Requires(&[write("construction.upgrade")]),
    "CancelConstruction": Command::CancelConstruction { .. } => Access::Requires(&[write("construction.cancel")]),
} nested {
    "World.action": Command::World { action } => world_action(action),
    "StartManufacture.item.kind": Command::StartManufacture { item, .. } => manufacture(item),
} }

cases! { quote(QuoteRequest) {
    "Upgrade": QuoteRequest::Upgrade { .. } => Access::Requires(&[read("construction.upgrade_quote")]),
    "Demolition": QuoteRequest::Demolition { .. } => Access::Requires(&[read("construction.demolition_quote")]),
    "Research": QuoteRequest::Research { .. } => Access::Requires(&[read("research.quote")]),
    "Manufacture": QuoteRequest::Manufacture { .. } => Access::Requires(&[read("manufacturing.quote")]),
    "Transport": QuoteRequest::Transport { .. } => Access::Requires(&[read("fleet.quote")]),
    "Fleet": QuoteRequest::Fleet { .. } => Access::Requires(&[read("fleet.quote")]),
} }

cases! { progression_options(QuoteRequest) {
    "Upgrade": QuoteRequest::Upgrade { .. } => Access::Requires(&[read("construction.upgrade_options")]),
    "Demolition": QuoteRequest::Demolition { .. } => Access::Requires(&[read("construction.demolition_options")]),
    "Research": QuoteRequest::Research { .. } => Access::Requires(&[read("research.options")]),
    "Manufacture": QuoteRequest::Manufacture { .. } => Access::Requires(&[read("manufacturing.options")]),
    "Transport": QuoteRequest::Transport { .. } => Access::Unsupported,
    "Fleet": QuoteRequest::Fleet { .. } => Access::Unsupported,
} }

cases! { world_query(WorldQueryKind) {
    "JumpQuote": WorldQueryKind::JumpQuote { .. } => Access::Requires(&[read("fleet.jump_quote")]),
    "Tutorial": WorldQueryKind::Tutorial => Access::Requires(&[read("tutorial.view")]),
    "MissionSites": WorldQueryKind::MissionSites => Access::Requires(&[read("sites.list")]),
    "ResolveMissionSite": WorldQueryKind::ResolveMissionSite { .. } => Access::Requires(&[read("sites.resolve")]),
    "DepotSupplyQuote": WorldQueryKind::DepotSupplyQuote { .. } => Access::Requires(&[read("depot.supply_quote")]),
    "AbandonmentQuote": WorldQueryKind::AbandonmentQuote { .. } => Access::Requires(&[read("colony.abandon_quote")]),
    "MissileQuote": WorldQueryKind::MissileQuote { .. } => Access::Requires(&[read("missiles.quote")]),
    "Galaxy": WorldQueryKind::Galaxy { .. } => Access::Requires(&[read("galaxy.system")]),
    "ResolveDestination": WorldQueryKind::ResolveDestination { .. } => Access::Requires(&[read("galaxy.resolve")]),
    "FleetQuote": WorldQueryKind::FleetQuote { .. } => Access::Requires(&[read("fleet.quote")]),
    "FleetEstimate": WorldQueryKind::FleetEstimate { .. } => Access::Requires(&[read("fleet.estimate")]),
} }

cases! { profile_source(ProfileSource) {
    "SelfAccount": ProfileSource::SelfAccount => Access::Requires(&[read("profiles.lookup")]),
    "Rankings": ProfileSource::Rankings { .. } => Access::Requires(&[read("profiles.lookup"), read("rankings.view")]),
    "Galaxy": ProfileSource::Galaxy { .. } => Access::Requires(&[read("profiles.lookup"), read("galaxy.system")]),
    "Incoming": ProfileSource::Incoming => Access::Requires(&[read("profiles.lookup"), read("empire.overview")]),
    "Report": ProfileSource::Report { .. } => Access::Requires(&[read("profiles.lookup"), read("reports.detail")]),
} }

cases! { report_share(ReportShareAction) {
    "Status": ReportShareAction::Status => Access::Requires(&[read("reports.share_status")]),
    "Create": ReportShareAction::Create { .. } => Access::Requires(&[write("reports.create_share")]),
    "Revoke": ReportShareAction::Revoke => Access::Requires(&[write("reports.revoke_share")]),
} }

cases! { alliance_query(AllianceQuery) {
    "Wars": AllianceQuery::Wars => Access::Requires(&[read("alliance.wars")]),
    "Directory": AllianceQuery::Directory { .. } => Access::Requires(&[read("alliance.directory")]),
    "Mine": AllianceQuery::Mine => Access::Requires(&[read("alliance.mine")]),
    "Detail": AllianceQuery::Detail { .. } => Access::Requires(&[read("alliance.detail")]),
} }

cases! { alliance_action(AllianceAction) {
    "Create": AllianceAction::Create { .. } => Access::Requires(&[write("alliance.create")]),
    "Join": AllianceAction::Join { .. } => Access::Requires(&[write("alliance.join")]),
    "Apply": AllianceAction::Apply { .. } => Access::Requires(&[write("alliance.apply")]),
    "Withdraw": AllianceAction::Withdraw { .. } => Access::Requires(&[write("alliance.withdraw")]),
    "Accept": AllianceAction::Accept { .. } => Access::Requires(&[write("alliance.accept")]),
    "Reject": AllianceAction::Reject { .. } => Access::Requires(&[write("alliance.reject")]),
    "Leave": AllianceAction::Leave { .. } => Access::Requires(&[write("alliance.leave")]),
    "Kick": AllianceAction::Kick { .. } => Access::Requires(&[write("alliance.kick")]),
    "Update": AllianceAction::Update { .. } => Access::Requires(&[write("alliance.update")]),
    "SavePresentation": AllianceAction::SavePresentation { .. } => Access::Requires(&[write("alliance.save_presentation")]),
    "SetRecruitmentProfile": AllianceAction::SetRecruitmentProfile { .. } => Access::Requires(&[write("alliance.set_recruitment")]),
    "SetInvitation": AllianceAction::SetInvitation { .. } => Access::Requires(&[write("alliance.set_invitation")]),
    "SaveRole": AllianceAction::SaveRole { .. } => Access::Requires(&[write("alliance.save_role")]),
    "DeleteRole": AllianceAction::DeleteRole { .. } => Access::Requires(&[write("alliance.delete_role")]),
    "AssignRoles": AllianceAction::AssignRoles { .. } => Access::Requires(&[write("alliance.assign_roles")]),
    "Transfer": AllianceAction::Transfer { .. } => Access::Requires(&[write("alliance.transfer")]),
    "DeclareWar": AllianceAction::DeclareWar { .. } => Access::Requires(&[write("alliance.manage_wars")]),
    "OfferPeace": AllianceAction::OfferPeace { .. } => Access::Requires(&[write("alliance.manage_wars")]),
    "AcceptPeace": AllianceAction::AcceptPeace { .. } => Access::Requires(&[write("alliance.manage_wars")]),
    "DeclinePeace": AllianceAction::DeclinePeace { .. } => Access::Requires(&[write("alliance.manage_wars")]),
    "SurrenderWar": AllianceAction::SurrenderWar { .. } => Access::Requires(&[write("alliance.manage_wars")]),
    "Disband": AllianceAction::Disband { .. } => Access::Requires(&[write("alliance.disband")]),
    "CreatePost": AllianceAction::CreatePost { .. } => Access::Requires(&[write("alliance.create_post")]),
    "EditPost": AllianceAction::EditPost { .. } => Access::Requires(&[write("alliance.edit_post")]),
    "DeletePost": AllianceAction::DeletePost { .. } => Access::Requires(&[write("alliance.delete_post")]),
    "PinPost": AllianceAction::PinPost { .. } => Access::Requires(&[write("alliance.pin_post")]),
} }

cases! { alliance_media(AllianceMediaAction) {
    "List": AllianceMediaAction::List => Access::Requires(&[read("alliance_media.list")]),
    "Begin": AllianceMediaAction::Begin { .. } => Access::Requires(&[write("alliance_media.upload")]),
    "Delete": AllianceMediaAction::Delete { .. } => Access::Requires(&[write("alliance_media.delete")]),
} }

cases! { chat_query(ChatQuery) {
    "Rooms": ChatQuery::Rooms => Access::Requires(&[read("chat.rooms")]),
    "History": ChatQuery::History { .. } => Access::Requires(&[read("chat.history")]),
} }

cases! { chat_action(ChatAction) {
    "Send": ChatAction::Send { .. } => Access::Requires(&[write("chat.send")]),
    "Read": ChatAction::Read { .. } => Access::Requires(&[write("chat.mark_read")]),
} }

cases! { social_query(SocialQuery) {
    "UnreadSummary": SocialQuery::UnreadSummary { .. } => Access::Requires(&[read("social.unread_summary")]),
    "PressNotices": SocialQuery::PressNotices { .. } => Access::Requires(&[read("press.inbox")]),
    "Conversations": SocialQuery::Conversations { .. } => Access::Requires(&[read("social.conversations")]),
    "ArchivedConversations": SocialQuery::ArchivedConversations { .. } => Access::Requires(&[read("social.archived_conversations")]),
    "Messages": SocialQuery::Messages { .. } => Access::Requires(&[read("social.messages")]),
    "Circulars": SocialQuery::Circulars { .. } => Access::Requires(&[read("social.circulars")]),
    "ArchivedCirculars": SocialQuery::ArchivedCirculars { .. } => Access::Requires(&[read("social.archived_circulars")]),
    "Contacts": SocialQuery::Contacts { .. } => Access::Requires(&[read("social.contacts")]),
} }

cases! { inbox_read(InboxReadTarget) {
    "ReadReport": InboxReadTarget::ReadReport { .. } => crate::player_permissions::routes::REPORTS_MARK_READ,
    "Read": InboxReadTarget::Read { .. } => Access::Requires(&[write("social.mark_read")]),
    "ReadCircular": InboxReadTarget::ReadCircular { .. } => Access::Requires(&[write("social.mark_circular_read")]),
    "ReadApplication": InboxReadTarget::ReadApplication { .. } => Access::Requires(&[write("social.mark_application_read")]),
    "ReadPressNotice": InboxReadTarget::ReadPressNotice { .. } => Access::Requires(&[write("press.mark_notice_read")]),
} }

cases! { archive_inbox(InboxMoveTarget) {
    "Report": InboxMoveTarget::Report { .. } => Access::Requires(&[write("reports.set_hidden")]),
    "Conversation": InboxMoveTarget::Conversation { .. } => Access::Requires(&[write("social.hide")]),
    "Circular": InboxMoveTarget::Circular { .. } => Access::Requires(&[write("social.hide_circular")]),
    "PressNotice": InboxMoveTarget::PressNotice { .. } => Access::Requires(&[write("press.hide_notice")]),
} }

cases! { restore_inbox(InboxMoveTarget) {
    "Report": InboxMoveTarget::Report { .. } => Access::Requires(&[write("reports.set_hidden")]),
    "Conversation": InboxMoveTarget::Conversation { .. } => Access::Requires(&[write("social.restore")]),
    "Circular": InboxMoveTarget::Circular { .. } => Access::Requires(&[write("social.restore_circular")]),
    "PressNotice": InboxMoveTarget::PressNotice { .. } => Access::Requires(&[write("press.restore_notice")]),
} }

cases! { social_action(SocialAction) {
    "ArchiveInbox": SocialAction::ArchiveInbox { .. } => Access::Each("archive_inbox"),
    "RestoreInbox": SocialAction::RestoreInbox { .. } => Access::Each("restore_inbox"),
    "Send": SocialAction::Send { .. } => Access::Requires(&[write("social.send")]),
    "Read": SocialAction::Read { .. } => Access::Requires(&[write("social.mark_read")]),
    "Hide": SocialAction::Hide { .. } => Access::Requires(&[write("social.hide")]),
    "Restore": SocialAction::Restore { .. } => Access::Requires(&[write("social.restore")]),
    "Circular": SocialAction::Circular { .. } => Access::Requires(&[write("social.send_circular")]),
    "ReadApplication": SocialAction::ReadApplication { .. } => Access::Requires(&[write("social.mark_application_read")]),
    "ReadPressNotice": SocialAction::ReadPressNotice { .. } => Access::Requires(&[write("press.mark_notice_read")]),
    "HidePressNotice": SocialAction::HidePressNotice { .. } => Access::Requires(&[write("press.hide_notice")]),
    "RestorePressNotice": SocialAction::RestorePressNotice { .. } => Access::Requires(&[write("press.restore_notice")]),
    "ReadCircular": SocialAction::ReadCircular { .. } => Access::Requires(&[write("social.mark_circular_read")]),
    "HideCircular": SocialAction::HideCircular { .. } => Access::Requires(&[write("social.hide_circular")]),
    "RestoreCircular": SocialAction::RestoreCircular { .. } => Access::Requires(&[write("social.restore_circular")]),
    "RequestFriend": SocialAction::RequestFriend { .. } => Access::Requires(&[write("social.request_friend")]),
    "AcceptFriend": SocialAction::AcceptFriend { .. } => Access::Requires(&[write("social.accept_friend")]),
    "RemoveFriend": SocialAction::RemoveFriend { .. } => Access::Requires(&[write("social.remove_friend")]),
    "Block": SocialAction::Block { .. } => Access::Requires(&[write("social.block")]),
    "Unblock": SocialAction::Unblock { .. } => Access::Requires(&[write("social.unblock")]),
} }

cases! { press_query(PressQuery) {
    "Desk": PressQuery::Desk { .. } => Access::Requires(&[read("press.desk")]),
    "ArticleFeedback": PressQuery::ArticleFeedback { .. } => Access::Requires(&[read("press.feedback")]),
    "Inbox": PressQuery::Inbox { .. } => Access::Requires(&[read("press.inbox")]),
    "PreviewReport": PressQuery::PreviewReport { .. } => Access::Requires(&[read("press.preview_report"), read("reports.detail")]),
} }

cases! { press_action(PressAction) {
    "SetArticleVote": PressAction::SetArticleVote { .. } => Access::Requires(&[write("press.vote")]),
    "WriteToEditor": PressAction::WriteToEditor { .. } => Access::Requires(&[write("press.write_to_editor")]),
    "PlaceAd": PressAction::PlaceAd { .. } => Access::Requires(&[write("press.place_ad")]),
    "WithdrawAd": PressAction::WithdrawAd { .. } => Access::Requires(&[write("press.withdraw_ad")]),
    "Respond": PressAction::Respond { .. } => Access::Requires(&[write("press.reply")]),
    "Decline": PressAction::Decline { .. } => Access::Requires(&[write("press.decline")]),
    "MutePress": PressAction::MutePress { .. } => Access::Requires(&[write("press.mute")]),
    "WriteToAuthor": PressAction::WriteToAuthor { .. } => Access::Requires(&[write("press.write_to_author")]),
    "Reply": PressAction::Reply { .. } => Access::Requires(&[write("press.reply")]),
    "ReadNotice": PressAction::ReadNotice { .. } => Access::Requires(&[write("press.mark_notice_read")]),
    "SubmitTip(report=absent,share_appearance=false)": PressAction::SubmitTip { report: None, share_appearance: false, .. } => Access::Requires(&[write("press.submit_tip")]),
    "SubmitTip(report=present,share_appearance=false)": PressAction::SubmitTip { report: Some(_), share_appearance: false, .. } => Access::Requires(&[write("press.submit_tip"), write("press.attach_report"), read("reports.detail")]),
    "SubmitTip(report=present,share_appearance=true)": PressAction::SubmitTip { report: Some(_), share_appearance: true, .. } => Access::Requires(&[write("press.submit_tip"), write("press.attach_report"), read("reports.detail"), write("press.share_appearance")]),
    "SubmitTip(report=absent,share_appearance=true)": PressAction::SubmitTip { report: None, share_appearance: true, .. } => Access::Unsupported,
    "Dispute(report=absent,share_appearance=false)": PressAction::Dispute { report: None, share_appearance: false, .. } => Access::Requires(&[write("press.dispute")]),
    "Dispute(report=present,share_appearance=false)": PressAction::Dispute { report: Some(_), share_appearance: false, .. } => Access::Requires(&[write("press.dispute"), write("press.attach_report"), read("reports.detail")]),
    "Dispute(report=present,share_appearance=true)": PressAction::Dispute { report: Some(_), share_appearance: true, .. } => Access::Requires(&[write("press.dispute"), write("press.attach_report"), read("reports.detail"), write("press.share_appearance")]),
    "Dispute(report=absent,share_appearance=true)": PressAction::Dispute { report: None, share_appearance: true, .. } => Access::Unsupported,
} }

cases! { profile_action(ProfileAction) {
    "Identity": ProfileAction::Identity { .. } => Access::Requires(&[write("profile.identity")]),
    "Visibility": ProfileAction::Visibility { .. } => Access::Requires(&[write("profile.visibility")]),
    "Select": ProfileAction::Select { .. } => Access::Requires(&[write("profile.select_event")]),
    "Publish": ProfileAction::Publish { .. } => Access::Requires(&[write("profile.publish_event")]),
} }

cases! { arrival(ArrivalAction) {
    "Load": ArrivalAction::Load => Access::Requires(&[read("arrival.view")]),
    "SetRecruitment": ArrivalAction::SetRecruitment { .. } => Access::Requires(&[write("arrival.set_recruitment")]),
    "SetAppearance": ArrivalAction::SetAppearance { .. } => Access::Requires(&[write("arrival.set_appearance")]),
    "Complete": ArrivalAction::Complete => Access::Requires(&[write("arrival.complete")]),
} }

cases! { insignia(InsigniaAction) {
    "Load": InsigniaAction::Load => Access::Projection(&[read("insignia.view")]),
    "Equip": InsigniaAction::Equip { .. } => Access::Projection(&[write("insignia.equip")]),
    // Editing the selected design refreshes it, and deleting it clears the selection.
    "Save": InsigniaAction::Save { .. } => Access::AccountRequires(&[write("insignia.equip")]),
    "Delete": InsigniaAction::Delete { .. } => Access::AccountRequires(&[write("insignia.equip")]),
} }

cases! { ship_appearance(ShipAppearanceAction) {
    "Load": ShipAppearanceAction::Load => Access::Projection(&[read("ship_appearance.view")]),
    "Equip": ShipAppearanceAction::Equip { .. } => Access::Projection(&[write("ship_appearance.equip")]),
    "Reset": ShipAppearanceAction::Reset { .. } => Access::Projection(&[write("ship_appearance.reset")]),
    "Cancel": ShipAppearanceAction::Cancel { .. } => Access::Projection(&[write("ship_appearance.cancel")]),
    "Retry": ShipAppearanceAction::Retry { .. } => Access::Projection(&[write("ship_appearance.retry")]),
    "Save(equip=false)": ShipAppearanceAction::Save { equip: false, .. } => Access::Account,
    "Save(equip=true)": ShipAppearanceAction::Save { equip: true, .. } => Access::AccountRequires(&[write("ship_appearance.equip")]),
} }

cases! { preferences(PlayerPreferencesRequest) {
    "preferences absent or null": PlayerPreferencesRequest { preferences: None, .. } => Access::Requires(&[read("preferences.view")]),
    "preferences present": PlayerPreferencesRequest { preferences: Some(_), .. } => Access::Requires(&[write("preferences.save")]),
} }

/// Collect the permissions of every item in a validated bulk options request.
pub fn bulk_options(requests: &[QuoteRequest]) -> Option<Vec<Permission>> {
    let mut required = std::collections::BTreeSet::new();
    for request in requests {
        let Access::Requires(permissions) = progression_options::classify(request) else {
            return None;
        };
        required.extend(permissions);
    }
    (!required.is_empty()).then(|| required.into_iter().collect())
}

pub type CaseTable = &'static [(&'static str, Access)];
pub const GROUPS: &[(&str, CaseTable)] = &[
    ("mission", mission::CASES),
    ("manufacture", manufacture::CASES),
    ("world_action", world_action::CASES),
    ("command", command::CASES),
    ("quote", quote::CASES),
    ("progression_options", progression_options::CASES),
    ("world_query", world_query::CASES),
    ("profile_source", profile_source::CASES),
    ("report_share", report_share::CASES),
    ("alliance_query", alliance_query::CASES),
    ("alliance_action", alliance_action::CASES),
    ("alliance_media", alliance_media::CASES),
    ("chat_query", chat_query::CASES),
    ("chat_action", chat_action::CASES),
    ("social_query", social_query::CASES),
    ("inbox_read", inbox_read::CASES),
    ("archive_inbox", archive_inbox::CASES),
    ("restore_inbox", restore_inbox::CASES),
    ("social_action", social_action::CASES),
    ("press_query", press_query::CASES),
    ("press_action", press_action::CASES),
    ("profile_action", profile_action::CASES),
    ("arrival", arrival::CASES),
    ("insignia", insignia::CASES),
    ("ship_appearance", ship_appearance::CASES),
    ("preferences", preferences::CASES),
];
