import XCTest
@testable import Orbit

final class ShipyardCatalogTests: XCTestCase {
    func testQueueUsesSelectedColonyAndMeasuresNextHullRatherThanWholeBatch() throws {
        let current: JSONValue = [
            "id": "c", "body": "home", "item": ["id": "SmallCargo"], "remaining": "40", "state": "Producing",
            "first_start_at": 100, "next_due_at": 500, "unit_duration_ms": 200, "final_due_at": 8_300
        ]
        let queued: JSONValue = [
            "id": "d", "body": "home", "item": ["id": "RocketLauncher"], "remaining": "2", "state": "PaidQueued",
            "first_start_at": 8_300, "unit_duration_ms": 100, "final_due_at": 8_500
        ]
        let other: JSONValue = ["id": "e", "body": "moon", "item": ["id": "Cruiser"], "state": "Producing"]
        let overview: JSONValue = ["progression": ["manufacturing": [queued, other, current]]]
        let queue = ShipyardBatch.orders(from: overview, body: "home")
        XCTAssertEqual(queue.map(\.name), ["Small Cargo", "Rocket Launcher"])
        XCTAssertEqual(queue.first?.unitProgress(now: 400), 0.5)
        XCTAssertEqual(queue.first?.unitProgress(now: 600), 1)
        XCTAssertNil(queue.last?.unitProgress(now: 400))
    }
}
