import XCTest
@testable import Orbit

final class EmpireTrafficTests: XCTestCase {
    let address: JSONValue = ["galaxy": 1, "system": 4, "position": 7]

    func testReturnAndMissileAtSameCoordinatesUseTheirActualBodyIdentities() throws {
        let view: JSONValue = [
            "bodies": [
                ["id": "moon", "kind": "Moon", "coordinates": address],
                ["id": "planet", "kind": "Planet", "coordinates": address]
            ],
            "missions": ["fleets": [[
                "id": "return", "intent": ["mission": "Transport", "origin": "moon", "destination": ["type":"Body","id":"planet"]],
                "leg": "Returning", "origin": address, "destination": address, "due_at": 10_000, "duration_ms": 20_000
            ]]],
            "missiles": [[
                "id": "missile", "origin": address, "target": address, "target_body": "moon", "target_kind":"Moon",
                "outgoing": true, "arrival_at": 6_000
            ]]
        ]
        let movements = EmpireTraffic.movements(in: view)
        XCTAssertEqual(movements.map(\.id), ["missile", "return"])
        for movement in movements {
            XCTAssertEqual(movement.departure.bodyID, "planet")
            XCTAssertEqual(movement.destination.bodyID, "moon")
        }
        let returning = try XCTUnwrap(movements.last)
        XCTAssertEqual(returning.progress(at: Date(timeIntervalSince1970: 5)), 0.75)
        XCTAssertNil(movements.first?.progress(at: Date(timeIntervalSince1970: 5)))
    }

    func testIncomingIntelligenceDoesNotInventOriginIdentityOrTravelProgress() throws {
        let fleet: JSONValue = ["sender": "p1", "target": "moon", "arrival_at": 8_000, "mission": "Espionage",
                                "origin": address, "ships": ["visibility": "Unknown"]]
        let view: JSONValue = [
            "bodies": [["id":"moon","kind":"Moon","coordinates":address]],
            "missions": ["incoming": [fleet, fleet]]
        ]
        let rows = EmpireTraffic.movements(in: view)
        XCTAssertEqual(Set(rows.map(\.id)).count, 2)
        let incoming = try XCTUnwrap(rows.first)
        XCTAssertTrue(incoming.hostile)
        XCTAssertEqual(incoming.sender, "p1")
        XCTAssertNil(incoming.departure.bodyID)
        XCTAssertEqual(incoming.departure.coordinates, address)
        XCTAssertEqual(incoming.destination.bodyID, "moon")
        XCTAssertNil(incoming.progress(at: Date(timeIntervalSince1970: 4)))
    }
}
