import XCTest
@testable import Orbit

final class UnifiedInboxTests: XCTestCase {
    func testChangedConversationDoesNotInheritOlderSelectionOrHideLaterMail() throws {
        func row(_ id: String) throws -> InboxItem {
            try XCTUnwrap(InboxItem(.conversation, [
                "contact": ["player": "peer", "username": "Pilot"],
                "latest": ["id": .string(id), "sender": "peer", "body": "Briefing"], "unread": true
            ], viewer: "me"))
        }
        let selected = try row("first"), newer = try row("second")
        XCTAssertNotEqual(selected.id, newer.id)
        XCTAssertEqual(selected.socialAction(.archive), ["type": "Hide", "player": "peer", "message": "first"])
        XCTAssertEqual(selected.socialAction(.read), ["type": "Read", "player": "peer", "message": "first"])
    }

    func testApplicationsAndStarredReportsAreProtectedWhileArchivedStarsCanBeRestored() throws {
        let notice = try XCTUnwrap(InboxItem(.application, ["id": "application", "read": false], viewer: "me"))
        XCTAssertFalse(notice.archivable)
        XCTAssertNil(notice.socialAction(.archive))
        XCTAssertEqual(notice.socialAction(.read), ["type": "ReadApplication", "application": "application"])
        let live = try XCTUnwrap(InboxItem(.report, ["id": "r", "starred": true, "hidden": false], viewer: "me"))
        let archived = try XCTUnwrap(InboxItem(.report, ["id": "old", "starred": true, "hidden": true], viewer: "me"))
        XCTAssertFalse(live.archivable)
        XCTAssertTrue(archived.archivable)
    }

    func testMetricSortKeepsKnownZeroAheadOfUnknownAndPreservesExactMicros() throws {
        func report(_ id: String, _ amount: JSONValue, _ at: Int64) throws -> InboxItem {
            try XCTUnwrap(InboxItem(.report, ["id": .string(id), "observed_at": .int(at), "fleet_investment": amount], viewer: "me"))
        }
        let rows = try [report("unknown", .null, 30), report("zero", "0", 25),
                        report("big", "12345678901234567890123456789012345678901234567892", 20),
                        report("bigger", "12345678901234567890123456789012345678901234567893", 10)]
        XCTAssertEqual(InboxItem.ordered(rows, sort: .fleet).map(\.sourceID), ["bigger", "big", "zero", "unknown"])
    }

    func testOlderAndNewerHistoryPagesOverlapWithoutDuplicatesOrNumberRounding() {
        let older: JSONValue = ["id": "a", "sequence": "99"]
        let later: JSONValue = ["id": "b", "sequence": "100"]
        XCTAssertEqual(InboxHistory.merge([later], [older, later]), [older, later])
    }

    func testOnlyRecipientCanAcceptAndRemoveUsesSpecificRequest() {
        let contact: JSONValue = ["player": "peer", "requested_by": "me", "request": "r", "accepted": false, "blocked": false]
        let outgoing = InboxContactAction.options(contact, viewer: "me")
        XCTAssertEqual(outgoing.map(\.title), ["Cancel request", "Block player"])
        XCTAssertEqual(outgoing[0].action, ["type": "RemoveFriend", "player": "peer", "request": "r"])
        let incoming = InboxContactAction.options(contact, viewer: "other")
        XCTAssertEqual(incoming.map(\.title), ["Accept friend", "Decline request", "Block player"])
    }

    func testHomewardPreviewsKeepOriginIdentitySeparateFromMissionTarget() {
        let origin: JSONValue = ["galaxy": 1, "system": 2, "position": 3]
        let target: JSONValue = ["galaxy": 1, "system": 9, "position": 7]
        func preview(_ kind: String) -> InboxReportPreview {
            let row: JSONValue = ["kind": .string(kind), "preview": ["kind": .string(kind),
                "origin_coordinates": origin, "origin_kind": "Moon", "destination_coordinates": target, "target_kind": "Planet"]]
            return InboxReportPreview(header: row, viewer: "me", names: [:])
        }
        XCTAssertEqual(preview("Returned").subtitle, "Home moon 1:2:3 · Mission target 1:9:7")
        XCTAssertEqual(preview("Recalled").subtitle, "Homeward to moon 1:2:3")
    }

    @MainActor
    func testRecoveredReceiptOnlyClearsTheMatchingRecipientsUnchangedDraft() {
        let drafts = InboxDrafts()
        drafts.bodies = ["peer": "Edited while offline", "other": "Sent text", "alliance": "Announcement"]
        drafts.confirmed(["type": "Send", "player": "peer", "body": "Sent text"])
        XCTAssertEqual(drafts.bodies["peer"], "Edited while offline")
        XCTAssertEqual(drafts.bodies["other"], "Sent text")
        drafts.confirmed(["type": "Circular", "alliance": "alliance", "body": "Announcement"])
        XCTAssertNil(drafts.bodies["alliance"])
    }
}
