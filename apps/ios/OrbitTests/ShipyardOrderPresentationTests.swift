import XCTest
@testable import Orbit

final class ShipyardOrderPresentationTests: XCTestCase {
    private let key: JSONValue = ["kind": "Ship", "id": "SmallCargo"]
    private let binding: JSONValue = ["player": "pilot"]
    private let amounts: JSONValue = ["metal": "8000000000000001", "crystal": "12000000000000000", "deuterium": "0"]

    private func quote(blockers: JSONValue = []) throws -> DevelopmentQuote {
        let request: JSONValue = ["type": "Manufacture", "body": "forge", "item": key, "quantity": "1"]
        let reply: JSONValue = [
            "request": request, "binding": binding, "blockers": blockers, "terms_hash": "terms",
            "terms": ["type": "Manufacture", "body": "forge", "item": key, "unit_duration_ms": 1,
                      "unit_cost": ["metal": "2000000000", "crystal": "2000000000", "deuterium": "0"]]
        ]
        return try XCTUnwrap(DevelopmentQuote(reply: reply, request: request, binding: binding))
    }

    func testMaxUsesTheLimitingResourceAndReservesStationedAndQueuedHulls() throws {
        let body: JSONValue = ["id": "forge", "amounts": amounts,
                               "inventories": [["item": key, "count": "9223372036854775777"]]]
        let batch: JSONValue = ["body": "forge", "item": key, "remaining": "21", "final_due_at": 1000]
        let view: JSONValue = ["sampled_at": 5, "progression": ["manufacturing": [batch]]]
        let snapshot = DevelopmentSnapshot(view: view, body: body)
        XCTAssertEqual(ShipyardOrderLimits.maximum(quote: try quote(), snapshot: snapshot), 9)
        let empty: JSONValue = ["id": "forge", "amounts": amounts]
        XCTAssertEqual(ShipyardOrderLimits.maximum(quote: try quote(), snapshot: .init(view: view, body: empty)), 4_000_000)
        XCTAssertEqual(ShipyardOrderLimits.maximum(quote: try quote(blockers: [["code": "PrerequisiteMissing"]]), snapshot: snapshot), 0)
        let other: JSONValue = ["id": "elsewhere", "amounts": amounts]
        XCTAssertEqual(ShipyardOrderLimits.maximum(quote: try quote(), snapshot: .init(view: view, body: other)), 0)
    }

    func testComparisonAppliesTheUnlockedDriveAndDoesNotInventUnknownResearch() throws {
        let hull: JSONValue = [
            "key": key, "mobile": true,
            "ship_statistics": [
                "propulsion": ["drive": "CombustionDrive", "drive_coefficient": ["1", "10"],
                               "fuel_consumption": "10", "base_speed": "5000", "cargo_capacity": "5000",
                               "impulse_upgrade": ["minimum_level": 5, "base_speed": "10000", "fuel_consumption": "20",
                                                   "drive_coefficient": ["1", "5"]]],
                "combat": ["attack_ticks": "1000", "technology_bonus": ["1", "10"]]
            ]
        ]
        let item = try XCTUnwrap(DevelopmentItem(hull))
        let rows = ShipyardFacts.rows(for: item, research: [["research": "ImpulseDrive", "level": 5]], current: true)
        XCTAssertEqual(rows.first { $0.label == "Drive" }?.value, "Impulse Drive")
        XCTAssertEqual(rows.first { $0.label == "Effective speed" }?.value, Decimal(20_000).formatted(.number))
        XCTAssertEqual(rows.first { $0.label == "Fuel per ship" }?.value, "20")
        XCTAssertEqual(rows.first { $0.label == "Attack" }?.value, "Unavailable")
        let base = ShipyardFacts.rows(for: item, research: [], current: false)
        XCTAssertEqual(base.first { $0.label == "Attack" }?.value, Decimal(string: "0.01")?.formatted(.number))
        let unknown = ShipyardFacts.rows(for: item, research: [], current: true)
        XCTAssertEqual(unknown.first { $0.label == "Effective speed" }?.value, "Unavailable")
    }

    func testInventoryCountsOnlyThisHullAndOriginAndRemainingPaidUnits() throws {
        let mobile = try XCTUnwrap(DevelopmentItem(["key": key, "mobile": true]))
        let body: JSONValue = ["id": "forge", "inventories": [["item": key, "count": "11"]]]
        let related: JSONValue = ["intent": ["origin": "forge"], "ships": [
            ["ship_type": "SmallCargo", "count": "3"], ["ship_type": "SmallCargo", "count": "4"],
            ["ship_type": "Cruiser", "count": "100"]]]
        let other: JSONValue = ["intent": ["origin": "other"], "ships": [["ship_type": "SmallCargo", "count": "20"]]]
        let batches: JSONValue = [
            ["body": "forge", "item": key, "quantity": "12", "remaining": "5"],
            ["body": "forge", "item": key, "quantity": "2", "remaining": "2"],
            ["body": "other", "item": key, "remaining": "9"],
            ["body": "forge", "item": ["kind": "Ship", "id": "Cruiser"], "remaining": "7"]]
        let view: JSONValue = ["missions": ["fleets": [related, other]], "progression": ["manufacturing": batches]]
        let snapshot = DevelopmentSnapshot(view: view, body: body)
        let counts = ShipyardInventory(item: mobile, snapshot: snapshot)
        XCTAssertEqual(counts.stationed, "11")
        XCTAssertEqual(counts.inFlight, "7")
        XCTAssertEqual(counts.onOrder, "7")
        let stationary = try XCTUnwrap(DevelopmentItem(["key": ["kind": "Ship", "id": "SolarSatellite"], "mobile": false]))
        XCTAssertNil(ShipyardInventory(item: stationary, snapshot: snapshot).inFlight)
    }

    func testOrderTermsPreserveExactMicroResourcesAndIdentifyFundingShortfall() throws {
        let body: JSONValue = ["amounts": ["metal": "9007199254740993", "crystal": "4999999", "deuterium": "500"]]
        let paid: JSONValue = ["metal": "9007199254740992", "crystal": "5000000", "deuterium": "0"]
        let metal = try XCTUnwrap(ShipyardMaterialBalance(resource: "metal", paid: paid, body: body))
        XCTAssertEqual(metal.after, Decimal(1))
        XCTAssertEqual(ShipyardMaterialBalance.formatted(metal.after), Decimal(string: "0.000001")!.formatted(.number.precision(.fractionLength(0...6))))
        XCTAssertEqual(ShipyardMaterialBalance(resource: "crystal", paid: paid, body: body)?.after, Decimal(-1))
        XCTAssertEqual(ShipyardMaterialBalance(resource: "deuterium", paid: paid, body: body)?.after, Decimal(500))
    }
}
