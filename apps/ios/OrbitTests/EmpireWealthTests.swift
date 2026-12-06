import XCTest
@testable import Orbit

final class EmpireWealthTests: XCTestCase {
    func testCountsEveryWorldAndOwnedCargoOnceBeforeRounding() {
        let view: JSONValue = [
            "bodies": [
                ["kind": "Planet", "amounts": ["metal": "9007199254740993"]],
                ["kind": "Moon", "amounts": ["metal": "999006"]]
            ],
            "missions": [
                "fleets": [["cargo": ["metal": "1"]], ["cargo": ["metal": "6000000"]]],
                "incoming": [["cargo": ["metal": "500000000"]]]
            ]
        ]
        let metal = EmpireResourceWealth.readings(in: view)[0]
        XCTAssertEqual(metal.worlds, Decimal(9_007_199_255_739_999 as Int64))
        XCTAssertEqual(metal.inFlight, 6_000_001)
        XCTAssertEqual(metal.total, Decimal(9_007_199_261_740_000 as Int64))
    }

    func testConfirmedEmptyFleetsAndUnavailableCargoAreDifferent() {
        let body: JSONValue = ["amounts": ["metal": "800000", "deuterium": "0"]]
        func readings(_ missions: JSONValue) -> [EmpireResourceWealth] {
            EmpireResourceWealth.readings(in: ["bodies": [body], "missions": missions])
        }
        let empty = readings(["fleets": []])
        XCTAssertEqual(empty[0].inFlight, 0)
        XCTAssertEqual(empty[0].total, 800_000)
        XCTAssertNil(empty[1].total)
        XCTAssertEqual(empty[2].total, 0)
        XCTAssertNil(readings(.null)[0].total)
        XCTAssertNil(readings(["fleets": [["cargo": [:]]]])[0].inFlight)
    }

    func testDossierFloorsRepeatingStorageRatiosBeforeConvertingToPercent() {
        let colony: JSONValue = [
            "amounts": ["metal": "20575000000", "crystal": "17464000000", "deuterium": "6800000000"],
            "capacity": ["metal": "255000000000", "crystal": "255000000000", "deuterium": "255000000000"]
        ]
        let stock = EmpireWorldStock(overview: [:], body: colony, at: nil)
        XCTAssertEqual(WorldBalance(resource: .metal, stock: stock).fill, "8% full")
        XCTAssertEqual(WorldBalance(resource: .crystal, stock: stock).fill, "6% full")
        XCTAssertEqual(WorldBalance(resource: .deuterium, stock: stock).fill, "2% full")
    }
}
