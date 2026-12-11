import XCTest
@testable import Orbit

final class AllianceWorkspaceTests: XCTestCase {
    func testPublicPageRefreshRetainsTheLastResponseUntilRecoveryOrDefinitiveLoss() {
        var state = PublicAllianceLoad()
        let page: JSONValue = ["summary": ["id": "first"]]
        let recoverable = OrbitFailure(site: "ios.http.status", message: "Refresh failed.", detail: "HTTP 503", status: 503)
        state.received(page)
        state.failed(recoverable)
        XCTAssertEqual(state.data, page)
        XCTAssertEqual(state.failure?.status, 503)

        let updated: JSONValue = ["summary": ["id": "first", "name": "New name"]]
        state.received(updated)
        XCTAssertEqual(state.data, updated)
        XCTAssertNil(state.failure)

        for error in [OrbitFailure(site: "ios.http.status", message: "Unavailable.", detail: "HTTP 404", status: 404),
                      OrbitFailure.invalid("ios.alliance.public.identity", "Identity mismatch")] {
            state.received(page)
            state.failed(error)
            XCTAssertNil(state.data)
            XCTAssertEqual(state.failure?.site, error.site)
        }
    }

    func testMembershipAndExistingApplicationTakePriorityOverOpenRecruitment() {
        let open: JSONValue = ["id": "target", "recruitment": "Open"]
        let pending: [JSONValue] = [["alliance": "target"]]
        XCTAssertEqual(AllianceRules.recruitment(summary: open, detail: ["summary": open], applications: pending), .alreadyMember)
        XCTAssertEqual(AllianceRules.recruitment(summary: open, detail: ["summary": ["id": "other"]], applications: []), .otherMember)
        XCTAssertEqual(AllianceRules.recruitment(summary: open, detail: .null, applications: pending), .pending)
        let otherApplications = Array(repeating: JSONValue(dictionaryLiteral: ("alliance", "other")), count: 5)
        XCTAssertEqual(AllianceRules.recruitment(summary: open, detail: .null, applications: otherApplications), .join)
        XCTAssertEqual(AllianceRules.recruitment(summary: ["id": "target", "recruitment": "Application"], detail: .null, applications: otherApplications), .limit)
    }

    func testRosterDoesNotExposeRoleIDsWhenNamesAreWithheld() {
        let member: JSONValue = ["player": "p", "roles": ["secret"]]
        XCTAssertEqual(AllianceRules.role(of: member, detail: ["leader": "other"]), "Member")
        XCTAssertEqual(AllianceRules.role(of: member, detail: ["leader": "p"]), "Leader")
    }

    func testOlderNoticesDeduplicateAndNeverMixAllianceRevisions() {
        let current: JSONValue = ["summary": ["id": "a"], "revision": 4, "posts": [["id": "pinned"], ["id": "new"]]]
        let next: JSONValue = ["summary": ["id": "a"], "revision": 4, "posts": [["id": "pinned"], ["id": "old"]], "next_post_before": "next"]
        XCTAssertEqual(AllianceRules.appendOlder(current: current, page: next)["posts"].arrayValue.map(\.allianceRowID), ["pinned", "new", "old"])
        let changed: JSONValue = ["summary": ["id": "a"], "revision": 5, "posts": []]
        XCTAssertEqual(AllianceRules.appendOlder(current: current, page: changed), changed)
    }

    func testRecruitmentLinksStayInTheirOriginAndUniverse() throws {
        let universe = "00000000-0000-4000-8000-000000000001", alliance = "00000000-0000-4000-8000-000000000002"
        let invite = "00000000-0000-4000-8000-000000000003"
        let origin = try XCTUnwrap(URL(string: "http://127.0.0.1:48180"))
        func read(_ path: String) -> AllianceInvitation? {
            URL(string: path, relativeTo: origin).flatMap { AllianceInvitation(url: $0.absoluteURL, universe: universe, origin: origin) }
        }
        XCTAssertEqual(read("/invite/\(universe)/\(invite)")?.invite, invite)
        XCTAssertEqual(read("/alliances/\(universe)/\(alliance)")?.alliance, alliance)
        XCTAssertEqual(read("/join/\(universe)?alliance=\(alliance)&invitation=\(invite)")?.invite, invite)
        XCTAssertNil(read("http://127.0.0.1:48181/alliances/\(universe)/\(alliance)"))
        XCTAssertNil(read("/alliances/\(alliance)/\(alliance)"))
        XCTAssertNil(read("/join/\(universe)?alliance=\(alliance)&alliance=\(invite)"))
    }

    func testHallMarkdownRetainsHeadingsListsAndLinks() {
        XCTAssertEqual(AllianceMarkdownText.lines("## Welcome to Dawnwatch\n- Bring a scout"), [.heading("Welcome to Dawnwatch"), .body("• Bring a scout")])
        let text = AllianceMarkdownText.inline("Meet at https://example.com or [our home](/).")
        XCTAssertEqual(text.runs.compactMap { $0.link?.host }, ["example.com", OrbitServer.origin.host].compactMap { $0 })
    }

    func testDirectorySendsFiltersToServerWithRequestedOffset() {
        let options = AllianceSearch(search: "Survey", recruiting: true, language: "de", beginners: "Welcome", activity: "Weekly", offset: 20)
        XCTAssertEqual(options.query, ["type": "Directory", "search": "Survey", "offset": 20, "recruiting_only": true,
                                       "language": "de", "beginners": "Welcome", "activity": "Weekly"])
        XCTAssertEqual(AllianceSearch().query["language"], .null)
    }
}
