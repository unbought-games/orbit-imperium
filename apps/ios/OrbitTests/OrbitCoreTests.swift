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

    func testPendingColonyWorkMatchesItsJournaledGameplayCommandAndBody() throws {
        let player = try PlayerBinding(binding)
        for kind in ["StartUpgrade", "StartDemolition", "StartManufacture"] {
            let command: JSONValue = ["type": .string(kind), "body": "haven"]
            let order = SavedOrder(command: command, overview: .null, binding: player, now: Date())
            XCTAssertEqual(order.gameplayCommandType(on: "haven"), kind)
            XCTAssertNil(order.gameplayCommandType(on: "home"))
        }
        let message = SavedOrder(community: .social, action: ["type": "Send", "body": "haven"],
                                 expectedRevision: nil, binding: player, now: Date())
        XCTAssertNil(message.gameplayCommandType(on: "haven"))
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

    func testPressTipWaitsForItsOwnDeliveryAndUnlocksAfterRejection() {
        let attempted: JSONValue = ["type": "SubmitTip", "body": "Report from Haven", "anonymous": true]
        var state = PressTipDelivery.awaiting(action: attempted, afterRevision: 7)
        state.reconcile(pending: true, revision: 7, confirmed: attempted)
        XCTAssertEqual(state, .awaiting(action: attempted, afterRevision: 7))
        // Even identical text from a previous tip is not an acknowledgement of this submission.
        state.reconcile(pending: false, revision: 7, confirmed: attempted)
        XCTAssertEqual(state, .editing)
        state = .awaiting(action: attempted, afterRevision: 7)
        state.reconcile(pending: false, revision: 8, confirmed: attempted)
        XCTAssertEqual(state, .delivered(anonymous: true))
    }

    func testPressLeadOpensPublishedIssueAndUsesServingDateForOlderRehearsals() throws {
        let id = "12345678-0000-4000-8000-000000000001"
        let universe = try PlayerBinding(binding).universe
        let entry: JSONValue = ["id": .string(id), "number": 17, "masthead": "The Record", "headline": "Trade routes open", "published_at": 172800000]
        let served = Date(timeIntervalSince1970: 90000)
        let old = try XCTUnwrap(EmpirePressEdition(entry, universe: universe, servedAt: served))
        XCTAssertTrue(old.rehearsal)
        XCTAssertEqual(old.url.path, "/newspaper/\(universe)/editions/\(id)")
        XCTAssertFalse(try XCTUnwrap(EmpirePressEdition(entry.replacingAdminField("rehearsal", false), universe: universe, servedAt: served)).rehearsal)
        XCTAssertFalse(CommunityCommand.newspaper.accepts(["command_id": .string(id), "ok": true]))
        XCTAssertTrue(CommunityCommand.newspaper.accepts(["command_id": .string(id), "id": .string(id)]))
    }

    func testRecoveredEmpireRenameReusesOriginalRevisionAndArchiveWireFormat() throws {
        let player = try PlayerBinding(binding)
        let action: JSONValue = ["type": "Identity", "identity": ["name": "Northern Reach", "tagline": "Still here", "title_id": "commander"]]
        let order = SavedOrder(community: .profile, action: action, expectedRevision: 12, binding: player, now: Date())
        let restored = try JSONDecoder().decode(SavedOrder.self, from: JSONEncoder().encode(order))
        XCTAssertEqual(restored.binding, player.json)
        XCTAssertEqual(restored.wirePayload, ["command_id": .string(order.id), "expected_revision": 12, "action": action])
        XCTAssertTrue(CommunityCommand.profile.accepts(["ok": true]))
        XCTAssertFalse(CommunityCommand.profile.accepts(["command_id": .string(order.id)]))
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
        XCTAssertEqual(ColonyResourceReading.compact(999_999), "0")
        XCTAssertEqual(ColonyResourceReading.compact(1_000_000), "1")
        XCTAssertEqual(ColonyResourceReading.compact(10_490_000_000), "10K")
        XCTAssertEqual(ColonyResourceReading.whole(ColonyResourceReading.number(value["metal"])), "18,446,744,073,709,551,616")
    }

    func testColonyHeaderUsesTheSelectedBodysEffectiveHourlyFlowAndEnergyBalance() {
        let body: JSONValue = [
            "amounts": ["metal": "14197978000000", "deuterium": "0"],
            "capacity": ["metal": "10000000000", "deuterium": "10000000000"],
            "production": ["metal": "999000000", "deuterium": "-25000000"],
            "energy": ["supply": "10500000", "demand": "13000000", "utilization": "750000"]
        ]
        let metal = ColonyResourceReading(.metal, body: body, production: .null)
        XCTAssertTrue(metal.storageFull)
        XCTAssertEqual(ColonyResourceReading.compact(metal.amount), "14M")
        XCTAssertEqual(metal.rate, 0)
        XCTAssertEqual(ColonyResourceReading(.deuterium, body: body, production: .null).rate, 0)
        let energy = ColonyResourceReading(.energy, body: body, production: .null)
        XCTAssertTrue(energy.shortfall)
        XCTAssertEqual(ColonyResourceReading.compact(energy.amount), "-3")
        XCTAssertEqual(ColonyResourceReading.whole(energy.utilization, divisor: 10_000), "75")
    }

    func testColonyHeaderFallsBackToSignedProductionAndDistinguishesMissingFromZero() {
        let production: JSONValue = ["net_deuterium_per_hour": ["sign": "Negative", "magnitude": "25000000"]]
        let body: JSONValue = ["amounts": ["deuterium": "7400000000"], "capacity": ["deuterium": "10000000000"]]
        let deut = ColonyResourceReading(.deuterium, body: body, production: production)
        XCTAssertEqual(deut.rate, -25_000_000)
        XCTAssertEqual(ColonyResourceReading.compact(deut.amount), "7.4K")
        XCTAssertNil(ColonyResourceReading(.metal, body: body, production: .null).rate)
        XCTAssertNil(ColonyResourceReading(.energy, body: body, production: .null).amount)
    }

    func testColonyPickerPlacesMoonsAfterTheirPlanetAndKeepsOrphansSelectable() {
        let at: JSONValue = ["galaxy": 1, "system": 19, "position": 6]
        let rows: [JSONValue] = [["id": "m", "kind": "Moon", "coordinates": at],
                                ["id": "a", "kind": "Planet"], ["id": "b", "kind": "Planet", "coordinates": at],
                                ["id": "orphan", "kind": "Moon", "moon": ["parent": "gone"]]]
        let ordered = ColonyOption.ordered(rows)
        XCTAssertEqual(ordered.map(\.id), ["a", "b", "m", "orphan"])
        XCTAssertEqual(ordered.map(\.nested), [false, false, true, false])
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
