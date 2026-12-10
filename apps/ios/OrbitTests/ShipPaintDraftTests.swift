import XCTest
@testable import Orbit

final class ShipPaintDraftTests: XCTestCase {
    private let skin: JSONValue = ["id": "orbit-base-small-cargo", "package_revision": "v1", "target": "SmallCargo", "available": true]
    private let dyes: JSONValue = [["id": "locked", "availability": "locked"], ["id": "free-gold", "availability": "available"],
                                  ["id": "free-steel", "availability": "available"]]
    private let emblem: JSONValue = ["placement": "near-wing", "treatment": "layers"]

    private func saved(_ revision: Int, primary: String) -> JSONValue {
        ["id": "design-a", "target": "SmallCargo", "name": "Freighter", "revision": .int(Int64(revision)),
         "recipe": ["version": 1, "skin_id": skin["id"], "package_revision": "v1", "primary": .string(primary),
                    "accent": "free-gold", "emblem": emblem]]
    }

    func testNewCargoChoosesAvailableDefaultDyesAndUsesSuppliedDesignIdentifier() throws {
        let state: JSONValue = ["catalog": .array([skin]), "dyes": dyes, "library": []]
        let draft = try XCTUnwrap(ShipPaintDraft.initial("SmallCargo", state: state, equipment: .null))
        XCTAssertEqual(draft.recipe["primary"], "free-steel")
        XCTAssertEqual(draft.recipe["accent"], "free-gold")
        XCTAssertNil(draft.problem(in: state))
        let action = draft.saveAction(id: "new-design", head: draft.head(in: state), equipmentRevision: 0)
        XCTAssertEqual(action["design"]["id"], "new-design")
        XCTAssertEqual(action["design"]["revision"], 0)
        XCTAssertEqual(action["expected_equipment_revision"], 0)
        XCTAssertEqual(action["equip"], true)
        XCTAssertNil(ShipPaintDraft.initial("Cruiser", state: state, equipment: .null))
    }

    func testOlderEquippedRecipeRetainsItsPaintAndSavesAgainstTheCapturedHead() throws {
        let state: JSONValue = ["catalog": .array([skin]), "dyes": dyes,
                                "library": .array([saved(7, primary: "free-steel"), saved(2, primary: "locked")])]
        let equipment: JSONValue = ["target": "SmallCargo", "design_id": "design-a", "design_revision": 2, "revision": 11]
        var draft = try XCTUnwrap(ShipPaintDraft.initial("SmallCargo", state: state, equipment: equipment))
        XCTAssertEqual(draft.revision, 2)
        XCTAssertEqual(draft.recipe["primary"], "locked")
        XCTAssertNotNil(draft.problem(in: state))
        XCTAssertTrue(draft.isSaved(in: state))
        draft.paint("primary", value: "free-gold")
        XCTAssertNil(draft.problem(in: state))
        XCTAssertFalse(draft.isSaved(in: state))
        let action = draft.saveAction(id: "unused", head: draft.head(in: state), equipmentRevision: 11)
        XCTAssertEqual(action["design"]["revision"], 7)
        XCTAssertEqual(action["design"]["id"], "design-a")
        XCTAssertEqual(action["design"]["recipe"]["emblem"], emblem)
        XCTAssertEqual(action["expected_equipment_revision"], 11)

        draft.id = ""
        let copy = draft.saveAction(id: "copy", head: draft.head(in: state), equipmentRevision: 11)
        XCTAssertEqual(copy["design"]["revision"], 0)
        XCTAssertEqual(copy["design"]["id"], "copy")
    }
}
