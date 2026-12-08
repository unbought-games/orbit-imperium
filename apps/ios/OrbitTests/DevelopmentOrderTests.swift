import XCTest
@testable import Orbit

final class DevelopmentOrderTests: XCTestCase {
    private let building: JSONValue = ["key": ["kind": "Building", "id": "MetalMine"], "enabled": true, "body_kinds": ["Planet"]]
    private let binding: JSONValue = ["player": "player-A", "epoch": "epoch-1"]
    private let ship: JSONValue = ["key": ["kind": "Ship", "id": "SmallCargo"], "enabled": true, "body_kinds": ["Planet"]]

    func testUpgradeUsesOnlyInspectedTermsOnInspectedBody() throws {
        let item = try XCTUnwrap(DevelopmentItem(building))
        let request = try XCTUnwrap(item.request(body: "haven", quantity: "1"))
        let reply: JSONValue = ["request": request, "binding": binding, "terms": ["target_level": 4],
                                "terms_hash": "agreed", "blockers": []]
        let quote = try XCTUnwrap(DevelopmentQuote(reply: reply, request: request, binding: binding))
        let expected: JSONValue = ["type": "StartUpgrade", "body": "haven", "building": "MetalMine", "expected_terms_hash": "agreed"]
        XCTAssertEqual(quote.command(for: request, binding: binding), expected)
        XCTAssertNil(quote.command(for: item.request(body: "meridian", quantity: "1"), binding: binding))
        XCTAssertNil(quote.command(for: request, binding: ["player": "player-B", "epoch": "epoch-1"]))
    }

    func testMalformedAndBlockedEstimatesCannotAuthorizeAnOrder() throws {
        let item = try XCTUnwrap(DevelopmentItem(building))
        let request = try XCTUnwrap(item.request(body: "haven", quantity: "1"))
        let reply: JSONValue = ["request": request, "binding": binding, "terms": ["target_level": 4],
                                "terms_hash": "agreed", "blockers": [["code": "InsufficientResources"]]]
        XCTAssertNil(DevelopmentQuote(reply: reply, request: request, binding: binding)?.command(for: request, binding: binding))
        XCTAssertNil(DevelopmentQuote(reply: reply, request: ["type": "Research"], binding: binding))
        var missing = reply.objectValue
        missing.removeValue(forKey: "blockers")
        XCTAssertNil(DevelopmentQuote(reply: .object(missing), request: request, binding: binding))
    }

    func testQueuedResearchKeepsSelectedHostAndChecksWaitingListForConfirmation() throws {
        let item = try XCTUnwrap(DevelopmentItem(["key": ["kind": "Research", "id": "EnergyTechnology"]]))
        let request = try XCTUnwrap(item.request(body: "haven", quantity: "1"))
        let response: JSONValue = ["request": request, "binding": binding, "terms_hash": "queued", "queue_position": 2,
                                   "terms": ["target_level": 4], "blockers": []]
        let quote = try XCTUnwrap(DevelopmentQuote(reply: response, request: request, binding: binding))
        XCTAssertEqual(quote.command(for: request, binding: binding)?["host"], "haven")
        XCTAssertNil(quote.command(for: item.request(body: "meridian", quantity: "1"), binding: binding))
        let view: JSONValue = ["progression": ["research_operation": ["id": "old", "host": "meridian",
                               "research": "EnergyTechnology", "target_level": 3, "waiting": [["host": "haven", "research": "EnergyTechnology", "target_level": 4]]]]]
        let confirm = DevelopmentConfirmation(quote: quote, receipt: ["result_ids": ["old"]])
        let selected = DevelopmentSnapshot(view: view, body: ["id": "haven"])
        XCTAssertTrue(selected.isLevelInProgress(item))
        XCTAssertEqual(confirm.message(for: item, snapshot: selected), "Energy Technology level 4 queued.")
        XCTAssertNil(confirm.message(for: item, snapshot: .init(view: view, body: ["id": "meridian"])))
    }

    func testWaitingOrderCardKeepsItsHostAndTrimsFromItsOriginalSlot() throws {
        let orders = WaitingLevelOrder.entries(in: ["id": "running", "queue_revision": "7", "waiting": [
            ["research": "ComputerTechnology", "host": "haven", "target_level": 3],
            ["research": "ComputerTechnology", "host": "meridian", "target_level": 4]
        ]])
        XCTAssertEqual(orders.map(\.host), ["haven", "meridian"])
        XCTAssertEqual(orders.map(\.target), ["Level 3", "Level 4"])
        XCTAssertEqual(orders.map(\.tailCount), [2, 1])
        XCTAssertEqual(orders.last?.removal, ["type": "TrimDevelopmentQueue", "operation": "running",
                                             "keep_waiting": 1, "expected_revision": "7"])
    }

    func testDemolitionUsesItsOwnReviewedQuote() throws {
        let item = try XCTUnwrap(DevelopmentItem(building))
        let request = try XCTUnwrap(item.request(body: "haven", quantity: "1", demolition: true))
        let response: JSONValue = ["request": request, "binding": binding, "terms_hash": "tear-down", "queue_position": 2,
                                   "terms": ["target_level": 0], "blockers": []]
        let quote = try XCTUnwrap(DevelopmentQuote(reply: response, request: request, binding: binding))
        XCTAssertEqual(quote.command(for: request, binding: binding)?["type"], "StartDemolition")
        XCTAssertNil(quote.command(for: item.request(body: "haven", quantity: "1"), binding: binding))
    }
    func testQueuedDemolitionConfirmsOnlyTheSubmittedSlotActionAndBody() throws {
        let item = try XCTUnwrap(DevelopmentItem(building))
        let request = try XCTUnwrap(item.request(body: "haven", quantity: "1", demolition: true))
        let reply: JSONValue = ["request": request, "binding": binding, "terms": ["target_level": 2],
                                "queue_position": 3, "blockers": []]
        let quote = try XCTUnwrap(DevelopmentQuote(reply: reply, request: request, binding: binding))
        let result = DevelopmentConfirmation(quote: quote, receipt: ["result_ids": ["mine"]])
        let demolition: JSONValue = ["building": "MetalMine", "action": "Demolition", "target_level": 2]
        let upgrade: JSONValue = ["building": "MetalMine", "action": "Upgrade", "target_level": 2]
        func message(_ waiting: [JSONValue], id: JSONValue = "mine", body: JSONValue = "haven") -> String? {
            let view: JSONValue = ["constructions": [["id": id, "body": "haven", "building": "MetalMine",
                                                        "target_level": 3, "waiting": .array(waiting)]]]
            return result.message(for: item, snapshot: .init(view: view, body: ["id": body, "levels": ["MetalMine": 2]]))
        }
        XCTAssertEqual(message([upgrade, demolition]), "Demolition of Metal Mine to level 2 queued.")
        XCTAssertNil(message([demolition, upgrade]))
        XCTAssertNil(message([demolition]))
        XCTAssertNil(message([upgrade, demolition], id: "replacement"))
        XCTAssertNil(message([upgrade, demolition], body: "meridian"))
    }

    func testRunningAndCompletedDemolitionUseTheDescendingLevel() throws {
        let item = try XCTUnwrap(DevelopmentItem(building))
        let request = try XCTUnwrap(item.request(body: "haven", quantity: "1", demolition: true))
        let reply: JSONValue = ["request": request, "binding": binding, "terms": ["target_level": 0], "blockers": []]
        let quote = try XCTUnwrap(DevelopmentQuote(reply: reply, request: request, binding: binding))
        let result = DevelopmentConfirmation(quote: quote, receipt: ["result_ids": ["teardown"]])
        let started: JSONValue = ["constructions": [["id": "teardown", "body": "haven", "building": "MetalMine", "target_level": 0]]]
        let original: JSONValue = ["id": "haven", "levels": ["MetalMine": 1]]
        XCTAssertEqual(result.message(for: item, snapshot: .init(view: started, body: original)), "Metal Mine demolition started.")
        XCTAssertNil(result.message(for: item, snapshot: .init(view: ["constructions": []], body: original)))
        XCTAssertEqual(result.message(for: item, snapshot: .init(view: ["constructions": []], body: ["id": "haven", "levels": ["MetalMine": 0]])),
                       "Metal Mine reached level 0.")
    }

    func testCompletedReceiptDisappearsWhenLaterWorkMovesPastItsTarget() throws {
        let technology: JSONValue = ["key": ["kind": "Research", "id": "EnergyTechnology"]]
        for (definition, demolition, laterLevel) in [(building, true, 2), (building, false, 4), (technology, false, 4)] {
            let item = try XCTUnwrap(DevelopmentItem(definition))
            let request = try XCTUnwrap(item.request(body: "haven", quantity: "1", demolition: demolition))
            let reply: JSONValue = ["request": request, "binding": binding, "terms": ["target_level": 3], "blockers": []]
            let quote = try XCTUnwrap(DevelopmentQuote(reply: reply, request: request, binding: binding))
            let receipt = DevelopmentConfirmation(quote: quote, receipt: ["result_ids": ["finished"]])
            func message(at level: Int) -> String? {
                let observed = JSONValue.int(Int64(level))
                let view: JSONValue = ["constructions": [], "research": [["research": "EnergyTechnology", "level": observed]]]
                let body: JSONValue = ["id": "haven", "levels": ["MetalMine": observed]]
                return receipt.message(for: item, snapshot: .init(view: view, body: body))
            }
            XCTAssertEqual(message(at: 3), "\(item.name) reached level 3.")
            XCTAssertNil(message(at: laterLevel), "\(item.name) is now level \(laterLevel)")
        }
    }

    func testManufacturingUsesExactQuotedQuantity() throws {
        let item = try XCTUnwrap(DevelopmentItem(ship))
        let max = "9223372036854775807"
        let request = try XCTUnwrap(item.request(body: "haven", quantity: max))
        let reply: JSONValue = ["request": request, "binding": binding, "terms": ["quantity": .string(max)],
                                "terms_hash": "agreed", "blockers": []]
        let quote = try XCTUnwrap(DevelopmentQuote(reply: reply, request: request, binding: binding))
        let command = try XCTUnwrap(quote.command(for: request, binding: binding))
        XCTAssertEqual(command["quantity"], .string(max))
        XCTAssertEqual(command["type"], "StartManufacture")
        XCTAssertNil(quote.command(for: item.request(body: "haven", quantity: "1"), binding: binding))
        for value in ["", "0", "01", "-1", "+1", "1.1", "１２", "9223372036854775808"] {
            XCTAssertNil(item.request(body: "haven", quantity: value))
        }
    }
    func testCancelledUpgradeClearsStartedMessageAndCompletionUsesConfirmedLevel() throws {
        let item = try XCTUnwrap(DevelopmentItem(building))
        let request = try XCTUnwrap(item.request(body: "haven", quantity: "1"))
        let reply: JSONValue = ["request": request, "binding": binding, "terms": ["target_level": 4], "blockers": []]
        let quote = try XCTUnwrap(DevelopmentQuote(reply: reply, request: request, binding: binding))
        let result = DevelopmentConfirmation(quote: quote, receipt: ["result_ids": ["upgrade-1"]])
        var body: JSONValue = ["id": "haven", "levels": ["MetalMine": 3]]
        let activeWork: JSONValue = ["constructions": [["body": "haven", "id": "upgrade-1", "building": "MetalMine", "target_level": 4]]]
        XCTAssertTrue(DevelopmentSnapshot(view: activeWork, body: body).isLevelInProgress(item))
        XCTAssertFalse(DevelopmentSnapshot(view: activeWork, body: ["id": "meridian"]).isLevelInProgress(item))
        XCTAssertEqual(result.message(for: item, snapshot: .init(view: activeWork, body: body)), "Metal Mine upgrade started.")
        XCTAssertNil(result.message(for: item, snapshot: .init(view: ["constructions": []], body: body)))
        body = ["id": "haven", "levels": ["MetalMine": 4]]
        XCTAssertEqual(result.message(for: item, snapshot: .init(view: ["constructions": []], body: body)), "Metal Mine reached level 4.")
    }
}
