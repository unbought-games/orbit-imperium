import XCTest
@testable import Orbit

final class CombatSimulatorTests: XCTestCase {
    private let ship: JSONValue = ["kind": "Ship", "id": "LightFighter"]
    private let sat: JSONValue = ["kind": "Ship", "id": "SolarSatellite"]
    private let defense: JSONValue = ["kind": "Defense", "id": "RocketLauncher"]
    private let funds: JSONValue = ["metal": "3000000", "crystal": "4000000", "deuterium": "5000000"]
    private var context: SimulationContext {
        let body: JSONValue = ["id": "home", "kind": "Planet", "inventories": [
            ["item": ship, "count": "27"], ["item": defense, "count": "8"]
        ]]
        let catalog: [JSONValue] = [ship, sat, defense].map { item in
            ["key": item, "mobile": .bool(item == ship), "technical_data": ["combat": [:]]]
        }
        let view: JSONValue = ["catalog": .array(catalog), "bodies": .array([body]),
                               "research": [["research": "WeaponsTechnology", "level": 5]]]
        let report: JSONValue = ["resources": ["visibility": "Known", "value": funds],
                                 "fleet": ["visibility": "Known", "value": [["item": sat, "count": "4"]]],
                                 "research": ["visibility": "Unknown"], "defenses": ["visibility": "Unknown"]]
        return .init(view: view, body: body, report: report)
    }
    private func filled() throws -> SimulationDraft {
        var draft = SimulationDraft()
        let attacker = SimulationParticipant.primary(.attacker)
        let fields = context.fields(attacker, imported: false)
        XCTAssertEqual(fields.compactMap(\.available), ["27"])
        let fleet = try XCTUnwrap(fields.first { $0.item == ship })
        draft.set(try XCTUnwrap(fleet.available), fleet, attacker)
        return draft
    }

    func testKnownUnknownAndReplacementOnlyAffectPrimaryDefender() throws {
        var draft = try filled()
        draft.add(.defender)
        let ally = try XCTUnwrap(draft.allies.first)
        let field = try XCTUnwrap(context.fields(ally, imported: false).first { $0.item == ship })
        draft.set("2", field, ally)
        let original = try draft.prepare(context).get()
        XCTAssertEqual(original["observed_resources"], funds)
        XCTAssertEqual(original["attacker"]["technology"], [5, 0, 0])
        XCTAssertEqual(original["defender"]["units"], [["item": sat, "count": 4]])
        let unknown = try XCTUnwrap(context.fields(.primary(.defender), imported: false).first { $0.item == defense })
        XCTAssertEqual(unknown.annotation("0"), "Not observed · assumed zero")

        try draft.useColony(in: context, includeShips: false)
        let imported = try draft.prepare(context).get()
        XCTAssertEqual(imported["defender"], ["units": [["item": defense, "count": 8]], "technology": [5, 0, 0]])
        XCTAssertEqual(imported["observed_resources"], .null)
        XCTAssertEqual(imported["attacker"], original["attacker"])
        XCTAssertEqual(imported["defending_allies"], original["defending_allies"])
        try draft.useColony(in: context, includeShips: true)
        XCTAssertEqual(try draft.prepare(context).get()["defender"]["units"].arrayValue.count, 2)
        draft.restoreReport()
        XCTAssertEqual(try draft.prepare(context).get(), original)
        draft.clearReport(in: context)
        let detached = SimulationContext(view: context.view, body: context.body)
        let cleared = try draft.prepare(detached).get()
        XCTAssertEqual(cleared["defender"], original["defender"])
        XCTAssertEqual(cleared["observed_resources"], .null)
    }

    func testAlliesShareCapAndRemovedSlotsDoNotReuseOldEdits() throws {
        var draft = try filled()
        draft.add(.attacker)
        let first = try XCTUnwrap(draft.allies.first)
        let field = try XCTUnwrap(context.fields(first, imported: false).first { $0.item == ship })
        draft.set("19,973", field, first)
        // The known defender adds four satellites to the combined cap.
        XCTAssertThrowsError(try draft.prepare(context).get())
        draft.set("19,969", field, first)
        XCTAssertEqual(try draft.prepare(context).get()["attacking_allies"].arrayValue.first?["units"], [["item": ship, "count": 19969]])
        draft.remove(first)
        draft.add(.attacker)
        let next = try XCTUnwrap(draft.allies.first)
        XCTAssertEqual(next.slot, first.slot)
        XCTAssertNotEqual(next.id, first.id)
        XCTAssertEqual(draft.value(field, next), "0")
        XCTAssertThrowsError(try draft.prepare(context).get())
        for _ in 0..<20 { draft.add(.attacker); draft.add(.defender) }
        XCTAssertEqual(draft.allies.filter { $0.side == .attacker }.count, 15)
        XCTAssertEqual(draft.allies.filter { $0.side == .defender }.count, 16)
    }

    func testUnsupportedObservedUnitsAndExcessiveTechnologyAreNeverDroppedOrClamped() throws {
        var draft = try filled()
        var report = try XCTUnwrap(context.report).objectValue
        let unknown: JSONValue = ["item": ["kind": "Ship", "id": "OtherShip"], "count": "9007199254740993"]
        report["fleet"] = ["visibility": "Known", "value": .array([unknown])]
        let unsupported = SimulationContext(view: context.view, body: context.body, report: .object(report))
        XCTAssertThrowsError(try draft.prepare(unsupported).get())
        try draft.useColony(in: unsupported, includeShips: false)
        XCTAssertNoThrow(try draft.prepare(unsupported).get())

        let defender = SimulationParticipant.primary(.defender)
        let tech = try XCTUnwrap(context.fields(defender, imported: true).first { $0.name == "WeaponsTechnology" })
        draft.set("101", tech, defender)
        XCTAssertThrowsError(try draft.prepare(unsupported).get())
        draft.set("100", tech, defender)
        XCTAssertEqual(try draft.prepare(unsupported).get()["defender"]["technology"], [100, 0, 0])
    }

    func testSamplesAggregateAlliedLossesLootAndWholeResourceRecyclers() throws {
        let force: JSONValue = ["units": [["item": ship, "count": 4]]]
        let inputs: JSONValue = ["attacker": force, "attacking_allies": .array([force]), "defender": ["units": []]]
        var samples: [JSONValue] = []
        for i in 0..<10 {
            let sample: JSONValue = ["outcome": i < 8 ? "AttackerVictory" : "MutualDestruction", "rounds": 2,
                "attacker": i < 8 ? [["item": ship, "count": 5]] : [], "defender": [],
                "surviving_cargo_capacity": "2000000", "estimated_loot": i < 8 ? funds : ["metal": "0", "crystal": "0", "deuterium": "0"],
                "debris": ["metal": "1900000", "crystal": "1900000", "deuterium": "0"], "moon_chance_percent": 3]
            samples.append(sample)
        }
        let response: JSONValue = ["profile_hash": "hash", "samples": .array(samples), "loot_rules_enabled": true,
                                   "available_loot": funds, "recycler_capacity": "2000000", "moons_enabled": true]
        let result = try SimulationResults(response: response, inputs: inputs, profile: "hash", moonBlocked: true)
        XCTAssertEqual(result.attackerWins, 8)
        XCTAssertEqual(result.draws, 2)
        XCTAssertEqual(result.units(.attacker).first?.start, 8)
        XCTAssertEqual(result.units(.attacker).first?.lost, 4)
        XCTAssertEqual(result.haulTotal, Decimal(string: "9.6")!.formatted())
        XCTAssertEqual(result.recyclers, "1")
        XCTAssertEqual(result.moon, 0)
        XCTAssertEqual(result.cargoShortfall, 10)
        XCTAssertThrowsError(try SimulationResults(response: response, inputs: inputs, profile: "different", moonBlocked: false))
    }
}
