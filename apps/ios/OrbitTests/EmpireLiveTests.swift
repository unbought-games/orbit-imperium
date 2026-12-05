import XCTest
@testable import Orbit

final class EmpireLiveTests: XCTestCase {
    func testPerWorldProductionStopsAtItsNextBoundaryAndPreservesCargo() {
        let view: JSONValue = [
            "as_of_ms": 1000, "progress": ["projection_limit": 51000],
            "bodies": [["id": "a", "amounts": ["metal": "900000", "crystal": "7000000", "deuterium": "500"],
                        "capacity": ["metal": "6000000", "crystal": "1000000", "deuterium": "5000000"],
                        "production": ["metal": "360000000", "crystal": "720000000", "deuterium": "-360000000"]]],
            "constructions": [["body": "a", "due_at": 21000]],
            "missions": ["fleets": [["cargo": ["metal": "430", "crystal": "0", "deuterium": "0"]]]]
        ]
        XCTAssertEqual(EmpireResourceWealth.readings(in: view, at: 11000)[0].total, 1_900_430)
        let later = EmpireResourceWealth.readings(in: view, at: 61000)
        XCTAssertEqual(later[0].total, 2_900_430)
        XCTAssertEqual(later[0].inFlight, 430)
        XCTAssertEqual(later[1].worlds, 7_000_000)
        XCTAssertEqual(later[2].worlds, 0)
    }

    @MainActor
    func testUpdateWaitsForTheAdvertisedRevisionBeforeAcknowledgment() async throws {
        let event = EmpireUpdate(cursor: "next", minimumRevision: 12, reset: false)
        var installed: UInt64 = 10
        var reads: [String?] = []
        var waits = 0
        try await event.synchronize(revision: { installed }, reload: { minimum in
            reads.append(minimum)
            installed += 1
        }, waitForReplica: { waits += 1 })
        XCTAssertEqual(reads, ["12", "12"])
        XCTAssertEqual(waits, 1)
        XCTAssertEqual(installed, 12)
    }

    func testCompleteBoundStreamFrameTriggersRefreshAndForeignFrameIsRejected() throws {
        let binding = try PlayerBinding(["account": .string(UUID().uuidString), "universe": .string(UUID().uuidString),
                                         "epoch": .string(UUID().uuidString), "player": .string(UUID().uuidString)])
        let value: JSONValue = ["binding": binding.json, "cursor": "next", "event": ["type": "Invalidate", "minimum_viewer_revision": "12"]]
        let json = String(decoding: try JSONEncoder().encode(value), as: UTF8.self)
        let frame = ": keepalive\r\n\r\nevent: game-update\r\ndata: \(json)\r\nid: next\r\n\r\n"
        var parser = EmpireUpdateParser()
        let updates = try frame.utf8.compactMap { try parser.consume($0, binding: binding) }
        XCTAssertEqual(updates.count, 1)
        XCTAssertEqual(updates.first?.minimumRevision, 12)
        XCTAssertEqual(updates.first?.cursor, "next")
        let wrong = frame.replacingOccurrences(of: binding.epoch, with: UUID().uuidString)
        XCTAssertThrowsError(try wrong.utf8.forEach { _ = try parser.consume($0, binding: binding) })
    }
}
