import XCTest
@testable import Orbit

final class FleetOrderTests: XCTestCase {
    private let at: JSONValue = ["galaxy": 1, "system": 37, "position": 6]
    private let funds: JSONValue = ["metal": "50000000", "crystal": "24000000", "deuterium": "9000000"]
    private var activeBody: JSONValue {
        ["body": ["id": "A", "kind": "Planet", "owner": "other", "vacation": false, "espionage_eligible": true],
         "moon": ["id": "B", "name": "Beacon"], "coordinates": at,
         "debris": ["field_identity": "D", "metal": "1000000", "crystal": "2000000"]]
    }
    private func targets(_ pos: JSONValue) -> [FleetTarget] {
        let capabilities: [JSONValue] = FleetMission.allCases.map { ["capability": .string($0.rawValue), "enabled": true] }
        return FleetOrders.targets(position: pos, galaxy: .null, overview: ["binding": ["player": "me"], "capabilities": .array(capabilities)], origin: "home")
    }
    func testGalaxyResolvesObservedBodyMoonAndDebrisIdentities() throws {
        let rows = targets(activeBody)
        XCTAssertEqual(rows.map(\.kind), [.planet, .moon, .debris])
        let moon = try XCTUnwrap(rows.first { $0.kind == .moon })
        XCTAssertEqual(moon.resolve["selection"], ["type": "BodyAt", "coordinates": at, "kind": "Moon"])
        XCTAssertTrue(moon.matches(["type": "Body", "id": "B", "expected_kind": "Moon", "expected_owner": "other"]))
        XCTAssertFalse(moon.matches(["type": "Body", "id": "A", "expected_kind": "Planet", "expected_owner": "other"]))
        XCTAssertFalse(moon.matches(["type": "Body", "id": "B", "expected_kind": "Moon", "expected_owner": "new-owner"]))
        let field = try XCTUnwrap(rows.first { $0.kind == .debris })
        XCTAssertFalse(field.matches(["type": "Debris", "coordinates": at, "field_identity": "replacement"]))
    }
    func testStationaryAndOtherInventoryCannotEnterShipManifest() {
        let view: JSONValue = [
            ["key": ["kind": "Ship", "id": "SmallCargo"], "mobile": true],
            ["key": ["kind": "Ship", "id": "SolarSatellite"], "mobile": false]
        ]
        let body: JSONValue = ["inventories": [
            ["item": ["kind": "Ship", "id": "SmallCargo"], "count": "9007199254740993"],
            ["item": ["kind": "Defense", "id": "MissileLauncher"], "count": "12"],
            ["item": ["kind": "Ship", "id": "SolarSatellite"], "count": "7"]
        ]]
        XCTAssertEqual(FleetOrders.inventory(body: body, catalog: view), ["SmallCargo": 9_007_199_254_740_993])
    }
    func testWholeUnitsPreserveExplicitZeroDuringServerFill() {
        var draft = FleetManifest()
        draft.ships = ["LightFighter": "1", "SmallCargo": "02"]
        draft.cargo = ["metal": "3", "deuterium": "0"]
        draft.fillRemaining = true
        XCTAssertNil(draft.problem(mission: .transport, inventory: ["SmallCargo": 2, "LightFighter": 1], balances: funds))
        let intent = draft.intent(origin: "A", owner: "me", destination: ["type": "Body"], mission: .transport)
        XCTAssertEqual(intent["cargo"], ["metal": "3000000", "deuterium": "0", "crystal": "0"])
        XCTAssertEqual(intent["cargo_fill"]["groups"], [["Crystal"]])
        XCTAssertEqual(intent["ships"].arrayValue.last?["count"], "2")
        var confirmed = intent.objectValue
        confirmed["ships"] = .array(intent["ships"].arrayValue.reversed())
        confirmed["cargo"] = ["metal": "3000000", "crystal": "21000000", "deuterium": "0"]
        var quote: JSONValue = ["profile_hash": "profile", "terms_hash": .string(String(repeating: "a", count: 64)),
                                "fuel": "2000000", "maximum_payload": "50000000", "duration_ms": 2000, "intent": .object(confirmed)]
        XCTAssertTrue(FleetQuote.matches(quote, intent: intent, profile: "profile"))
        XCTAssertFalse(FleetQuote.matches(quote, intent: intent, profile: "changed"))
        confirmed["cargo"] = ["metal": "3000000", "crystal": "20000000", "deuterium": "1000000"]
        quote = .object(quote.objectValue.merging(["intent": .object(confirmed)]) { _, new in new })
        XCTAssertFalse(FleetQuote.matches(quote, intent: intent, profile: "profile"))
    }
    func testQuoteRejectsChangedOwnerMissionAndCounts() {
        var draft = FleetManifest()
        draft.ships["SmallCargo"] = "5"
        let intent = draft.intent(origin: "A", owner: "P", destination: ["type": "Body", "id": "B"], mission: .transport)
        for (key, changed): (String, JSONValue) in [("mission", "Attack"), ("origin", "C"), ("destination", ["type": "Body", "id": "X"]),
                                                     ("ships", [["owner": "P", "ship_type": "SmallCargo", "count": "6"]])] {
            let reply: JSONValue = ["intent": .object(intent.objectValue.merging([key: changed]) { _, new in new }),
                                    "profile_hash": "profile", "terms_hash": .string(String(repeating: "a", count: 64)),
                                    "fuel": "1000000", "maximum_payload": "9000000", "duration_ms": 4]
            XCTAssertFalse(FleetQuote.matches(reply, intent: intent, profile: "profile"))
        }
    }
    func testRejectsOverflowsAndUnavailableShipsBeforeQuoting() {
        var draft = FleetManifest()
        draft.ships["SmallCargo"] = "03"
        XCTAssertNotNil(draft.problem(mission: .transport, inventory: ["SmallCargo": 2], balances: funds))
        XCTAssertNotNil(draft.problem(mission: .harvest, inventory: ["SmallCargo": 3], balances: funds))
        draft.cargo["crystal"] = "9223372036855"
        XCTAssertNotNil(draft.problem(mission: .transport, inventory: ["SmallCargo": 3], balances: funds))
        XCTAssertNil(FleetOrders.quantity("-1"))
        XCTAssertEqual(FleetOrders.quantity("9,007,199,254,740,993"), 9_007_199_254_740_993)
    }
}
