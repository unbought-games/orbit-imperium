import XCTest
@testable import Orbit

final class OrbitCoreTests: XCTestCase {
    private let binding: JSONValue = [
        "account": "10000000-0000-4000-8000-000000000001", "player": "10000000-0000-4000-8000-000000000002",
        "universe": "10000000-0000-4000-8000-000000000003", "epoch": "10000000-0000-4000-8000-000000000004",
        "new_server_field": ["enabled": true]
    ]

    func testOriginalCommandSurvivesProcessRestartWithoutLosingQuantityOrIdentity() throws {
        let player = try PlayerBinding(binding)
        let when = Date(timeIntervalSince1970: 1_800_000_000)
        let action: JSONValue = ["type": "StartManufacture", "body": "home", "quantity": "100000000000000000001"]
        let order = SavedOrder(command: action, overview: .null, binding: player, now: when)
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        try OrderJournal(binding: player, directory: folder).save(order)
        let nextLaunch = try OrderJournal(binding: player, directory: folder)
        let restored = try XCTUnwrap(nextLaunch.load())
        XCTAssertEqual(restored, order)
        XCTAssertEqual(restored.payload["gameplay"]["command"]["quantity"], "100000000000000000001")
        XCTAssertEqual(restored.payload["presence"]["command"]["action"]["paired_command_id"], .string(order.id))
        XCTAssertNotEqual(restored.payload["presence"]["command_id"].stringValue, order.id)
        let encodedMillis = String(order.id.prefix(8)) + String(order.id.dropFirst(9).prefix(4))
        XCTAssertEqual(encodedMillis, "01a3185c5000")
        XCTAssertEqual(Array(order.id)[14], "7")
        XCTAssertNil(restored.binding.objectValue["new_server_field"])
        XCTAssertTrue(restored.mayReplay(serverMilliseconds: 1_800_000_899_999))
        XCTAssertFalse(restored.mayReplay(serverMilliseconds: 1_800_000_900_000))
        XCTAssertFalse(restored.mayReplay(serverMilliseconds: 1_799_999_969_999))
        try nextLaunch.clear()
        XCTAssertNil(try nextLaunch.load())
    }

    func testPresenceFollowsTheCommandScopeEvenWhenAnotherColonyIsSelected() throws {
        let player = try PlayerBinding(binding)
        let view: JSONValue = [
            "constructions": [["id": "building", "body": "construction-colony"]],
            "progression": ["research_operation": ["id": "work", "host": "research-lab"]],
            "missions": ["fleets": [["id": "fleet", "intent": ["origin": "departure-moon"]]]]
        ]
        func body(for command: JSONValue) -> JSONValue {
            SavedOrder(command: command, overview: view, binding: player, now: Date())
                .payload["presence"]["command"]["action"]["body"]
        }
        for preference in ["MarkReportRead", "MarkReportsRead", "ArchiveReport", "SetReportHidden", "SetReportsHidden", "SetReportStarred"] {
            XCTAssertEqual(body(for: ["type": "World", "action": ["type": .string(preference)]]), .null)
        }
        XCTAssertEqual(body(for: ["type": "StartUpgrade", "body": "home"]), "home")
        XCTAssertEqual(body(for: ["type": "CancelConstruction", "operation": "building"]), "construction-colony")
        XCTAssertEqual(body(for: ["type": "StartResearch", "host": "research-lab"]), "research-lab")
        XCTAssertEqual(body(for: ["type": "CancelResearch", "operation": "work"]), "research-lab")
        XCTAssertEqual(body(for: ["type": "World", "action": ["type": "RecallMission", "fleet": "fleet"]]), "departure-moon")
    }

    func testCommunityReplayRetainsOptimisticRevisionAndExactEnvelope() throws {
        let player = try PlayerBinding(binding)
        let order = SavedOrder(community: .alliances, action: ["type": "PublishPost", "body": "Original draft"],
                               expectedRevision: 47, binding: player, now: Date(timeIntervalSince1970: 1_800_000_000))
        let restored = try JSONDecoder().decode(SavedOrder.self, from: JSONEncoder().encode(order))
        XCTAssertEqual(restored.community, .alliances)
        XCTAssertEqual(restored.payload, order.payload)
        XCTAssertEqual(restored.payload["context"]["binding"], player.json)
        XCTAssertEqual(restored.payload["expected_revision"], 47)
        XCTAssertEqual(restored.id, order.id)
        XCTAssertNotEqual(restored.id, restored.payload["context"]["request_id"].stringValue)
        XCTAssertTrue(CommunityCommand.alliances.accepts(["alliance": player.json["universe"], "revision": 48, "future": true]))
        XCTAssertFalse(CommunityCommand.alliances.accepts(["message": .null]))
        XCTAssertFalse(CommunityCommand.social.accepts(["message": "not-a-uuid"]))
        XCTAssertTrue(CommunityCommand.social.accepts(["message": .null]))
    }

    func testUnreadSummaryCapsTheCombinedCountAndIncludesReports() throws {
        let counted = try InboxUnreadBadge.confirmed(["conversations": 2, "applications": 1, "circulars": 3, "reports": 7])
        XCTAssertEqual(counted.total, 13)
        XCTAssertEqual(try InboxUnreadBadge.confirmed(["conversations": 98, "applications": 1, "circulars": 0, "reports": 2]).total, 99)
        XCTAssertThrowsError(try InboxUnreadBadge.confirmed(["conversations": -1, "applications": 0, "circulars": 0, "reports": 0]))
    }

    func testLegacyBadgeIncludesUnreadBeyondAFullReadPageAndOnlyRequestsTheActiveFolder() async throws {
        var calls = 0
        let count = try await InboxUnreadBadge.legacyCount("Conversations") { query in
            calls += 1
            XCTAssertEqual(query["type"], "Conversations")
            if calls == 1 {
                XCTAssertEqual(query["cursor"], .null)
                let read: [JSONValue] = (0..<50).map { ["contact": ["player": .string(String($0))], "unread": false] }
                return ["conversations": .array(read), "next_cursor": "cursor"]
            }
            XCTAssertEqual(query["cursor"], "cursor")
            return ["conversations": [["contact": ["player": "older-peer"], "unread": true]], "next_cursor": .null]
        }
        XCTAssertEqual(count, 1)
        XCTAssertEqual(calls, 2)
    }

    func testPublicLinkTokensNeverAppearInHTTPDiagnostics() {
        XCTAssertEqual(OrbitHTTP.diagnosticPath("/v1/shared-reports/secret"), "/v1/shared-reports/[redacted]")
        XCTAssertEqual(OrbitHTTP.diagnosticPath("/v1/universes/u/invitations/secret/card"), "/v1/universes/u/invitations/[redacted]")
    }

    func testUnknownResponseFieldsAndResourceStrings() throws {
        let json = Data(#"{"metal":"18446744073709551616000000","new_field":{"data":[null,true,1.5]}}"#.utf8)
        let value = try JSONDecoder().decode(JSONValue.self, from: json)
        XCTAssertEqual(value["metal"].stringValue, "18446744073709551616000000")
        XCTAssertEqual(value["new_field"]["data"].arrayValue.count, 3)
        XCTAssertEqual(ColonyLabel.balance(.string("999999")), "0")
        XCTAssertEqual(ColonyLabel.balance(.string("1000000")), "1")
        XCTAssertEqual(ColonyLabel.balance(.string("10490000000")), "10.4K")
    }

    func testSignInCallbackMustMatchSingleStateAndFixedRedirect() throws {
        let signIn = try NativeSignInAttempt()
        XCTAssertNotEqual(signIn.state, signIn.verifier)
        XCTAssertEqual(signIn.verifier.count, 43)
        let url = "orbitimperium://auth/callback?state=\(signIn.state)&code=one"
        XCTAssertEqual(try signIn.code(from: XCTUnwrap(URL(string: url))), "one")
        for bad in [url + "&code=two", url + "&state=\(signIn.state)", url.replacingOccurrences(of: "://auth/", with: "://elsewhere/"),
                    url.replacingOccurrences(of: signIn.state, with: "old"), url.replacingOccurrences(of: "callback?", with: "different?")] {
            XCTAssertThrowsError(try signIn.code(from: XCTUnwrap(URL(string: bad))))
        }
    }
}
