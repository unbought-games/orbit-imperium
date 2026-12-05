import XCTest
@testable import Orbit

final class EmpireWorldActionTests: XCTestCase {
    private let losses: JSONValue = [
        ["id": "planet", "kind": "Planet", "coordinates": ["galaxy": 1, "system": 2, "position": 3],
         "resources": ["metal": "10000000", "crystal": "10", "deuterium": "0"],
         "buildings": ["MetalMine": 1], "inventory": [], "construction": [], "manufacturing": []]
    ]

    private func quote(blockers: JSONValue, losses: JSONValue) -> JSONValue {
        ["body": "planet", "terms_hash": "reviewed", "release_at": 1000, "blockers": blockers, "losses": losses]
    }

    func testAbandonmentRequiresCorrectTargetCompleteLossesAndExplicitEmptyBlockers() throws {
        let clear = quote(blockers: [], losses: losses)
        let reviewed = try WorldAbandonmentQuote(clear, planetID: "planet")
        XCTAssertEqual(reviewed.command, ["type": "World", "action": ["type": "AbandonPlanet", "body": "planet", "expected_terms_hash": "reviewed"]])
        XCTAssertThrowsError(try WorldAbandonmentQuote(clear, planetID: "moon"))
        XCTAssertThrowsError(try WorldAbandonmentQuote(quote(blockers: .null, losses: losses), planetID: "planet"))
        XCTAssertThrowsError(try WorldAbandonmentQuote(quote(blockers: [], losses: []), planetID: "planet"))
        var missingQueue = losses.arrayValue[0].objectValue
        missingQueue.removeValue(forKey: "manufacturing")
        XCTAssertThrowsError(try WorldAbandonmentQuote(quote(blockers: [], losses: [.object(missingQueue)]), planetID: "planet"))
        let blocked = try WorldAbandonmentQuote(quote(blockers: ["Your homeworld cannot be abandoned."], losses: losses), planetID: "planet")
        XCTAssertNil(blocked.command)
        XCTAssertEqual(blocked.blockers, ["Your homeworld cannot be abandoned."])
    }

    func testRenameCountsUnicodeScalarsAndRejectsControlCharactersBeforeTrimming() {
        let fortyScalars = String(repeating: "🛰️", count: 20)
        XCTAssertNil(WorldName.problem(" " + fortyScalars + " ", kind: "Moon"))
        XCTAssertNotNil(WorldName.problem(fortyScalars + "!", kind: "Moon"))
        XCTAssertNotNil(WorldName.problem("Haven\n", kind: "Planet"))
        XCTAssertEqual(WorldName.trimmed("  New Haven  "), "New Haven")
    }
}
