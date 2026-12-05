import XCTest
@testable import Orbit

final class InboxReportReaderTests: XCTestCase {
    func testProjectedParticipantIsReadableWithoutOpeningAPlayerDossier() {
        let report = ReportObservation(payload: .null)
        guard case let .value(title, name) = report.identity("Defender", "participant-2") else {
            return XCTFail("A report-local participant must be plain text")
        }
        XCTAssertEqual(title, "Defender")
        XCTAssertEqual(name, "Participant 2 (identity hidden)")
        let id = UUID().uuidString.lowercased()
        guard case let .identity(_, _, linked, _) = report.identity("Defender", .string(id)) else {
            return XCTFail("A real player in an owned report retains its dossier")
        }
        XCTAssertEqual(linked, id)
    }

    func testDossierUsesAccountUsernameWhenEmpireNameIsBlank() {
        let blank = DossierName(display: ["username":"orionvale","identity":["name":"  "]], fallback: "Player 1005d51f")
        XCTAssertEqual(blank.primary, "orionvale")
        XCTAssertNil(blank.username)
        let named = DossierName(display: ["username":"orionvale","identity":["name":"Orion Command"]], fallback: "Player 1005d51f")
        XCTAssertEqual(named.primary, "Orion Command")
        XCTAssertEqual(named.username, "orionvale")
    }

    func testOldHarvestSeparatesCarriedCargoFromUnknownCollectedAmount() {
        let cargo: JSONValue = ["metal": "999999999999999999999999999999999999999999999999", "crystal":"0", "deuterium":"1"]
        let legacy = ReportObservation(payload: ["kind":"Harvested","cargo":cargo]).sections
        XCTAssertEqual(legacy.map(\.title), ["Harvested resources","Carried resources"])
        guard case .note(let note) = legacy[0].facts.first, case .resource("metal", let amount) = legacy[1].facts.first else {
            return XCTFail("Expected a historical warning and carried metal")
        }
        XCTAssertTrue(note.contains("unavailable"))
        XCTAssertEqual(amount.filter(\.isNumber), String(repeating: "9", count: 42))

        let current = ReportObservation(payload: ["kind":"Harvested","cargo":cargo,"harvested":["metal":"1000000","crystal":"0","deuterium":"0"]]).sections
        XCTAssertEqual(current.map(\.title), ["Harvested resources"])
        guard case .resource("metal","1") = current[0].facts.first else { return XCTFail("Expected collected metal rather than total cargo") }
    }

    func testSpyReportSeparatesUnknownFromEmptyAndKnownZero() throws {
        let p: JSONValue = ["kind":"Espionage","target":["kind":"Planet"],"resources":["visibility":"Unknown"],
                            "fleet":["visibility":"Known","value":[]],
                            "buildings":["visibility":"Known","value":["MetalMine":0,"LunarBase":0,"ResearchLab":3]]]
        let sections = ReportObservation(payload: p).sections
        guard case .note(let hidden) = sections.first(where: { $0.title == "Resources" })?.facts.first else { return XCTFail() }
        XCTAssertTrue(hidden.contains("Unknown"))
        guard case .note("No stationed ships") = sections.first(where: { $0.title == "Stationed ships" })?.facts.first else { return XCTFail() }
        let buildings = try XCTUnwrap(sections.first(where: { $0.title == "Buildings" }))
        XCTAssertEqual(buildings.facts.count, 2)
        guard case .disclosure("Mines", let rows) = buildings.facts.first,
              case .value("Metal Mine", "Level 0") = rows.first else { return XCTFail("Known zero mine was lost") }
    }

    func testCombatDistinguishesTwoForcesWithTheSameOwnerAndAccountsForRecovery() throws {
        let unit: JSONValue = ["kind":"Defense","id":"RocketLauncher"]
        func force(_ origin: String, _ count: String) -> JSONValue {
            ["side":"Defender","owner":"same","origin":["Stationed":.string(origin)],"units":[["item":unit,"count":.string(count)]]]
        }
        let start = force("moon","100000000000000000000000000000000000000000000001")
        let end: JSONValue = [force("planet","95"), force("moon","1")]
        let result = try XCTUnwrap(ReportObservation.forceRows(start, end: end, recovery: [force("moon","2")]).first)
        XCTAssertEqual(result.finish, "1")
        XCTAssertEqual(result.permanent, "99999999999999999999999999999999999999999999998")
        XCTAssertNil(ReportObservation.forceRows(start, end: end, recovery: .null).first?.permanent)
        XCTAssertNil(ReportObservation.forceRows(start, end: [force("planet","2")], recovery: []).first?.finish)
        XCTAssertEqual(ReportObservation.forceRows(start, end: end, recovery: []).first?.recovered, "0")
    }

    func testReportAttackRejectsAReplacementBodyAtTheSameCoordinates() throws {
        let at: JSONValue = ["galaxy":1,"system":2,"position":3]
        let p: JSONValue = ["kind":"Espionage","target":["coordinates":at,"body":"original","owner":"player","kind":"Moon"]]
        let view: JSONValue = ["binding":["player":"viewer"],"capabilities":[["capability":"Attack","enabled":true]]]
        func system(_ id: String) -> JSONValue {
            ["galaxy":1,"system":2,"positions":[["coordinates":at,"body":["id":"planet","owner":"player"],"moon":["id":.string(id)]]]]
        }
        XCTAssertThrowsError(try ReportFleetSelection.resolve(payload: p, mission: .attack, galaxy: system("replacement"), overview: view, origin:"home"))
        XCTAssertEqual(try ReportFleetSelection.resolve(payload: p, mission: .attack, galaxy: system("original"), overview: view, origin:"home").target.kind, .moon)
    }
}
