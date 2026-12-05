import SwiftUI
import XCTest
@testable import Orbit

final class AllianceManagementTests: XCTestCase {
    func testOfficerCannotRemoveMemberWhoDelegatesBeyondTheirAuthority() {
        let detail: JSONValue = ["leader": "leader", "permissions": ["KickMembers", "ViewMembers"], "grantable_permissions": [],
            "roles": [["id": "member", "is_default": true, "permissions": ["ViewMembers"], "grantable_permissions": []],
                      ["id": "officer", "is_default": false, "permissions": [], "grantable_permissions": ["ViewMembers"]]]]
        let officer: JSONValue = ["player": "other", "roles": ["member", "officer"]]
        XCTAssertFalse(AllianceAuthority.canAffect(officer, detail: detail, player: "me"))
        XCTAssertTrue(AllianceAuthority.canAffect(["player": "other", "roles": ["member"]], detail: detail, player: "me"))
        XCTAssertTrue(AllianceAuthority.canAffect(officer, detail: detail, player: "leader"))
        XCTAssertFalse(AllianceAuthority.canAffect(["player": "leader", "roles": []], detail: detail, player: "me"))
        XCTAssertFalse(AllianceAuthority.canEdit(detail["roles"].arrayValue[1], detail: detail))
    }

    func testPublicTemplateSwitchDoesNotOverwriteOtherTemplatesOrSendComputedCrestAppearance() {
        let crest: JSONValue = ["kind": "composition", "recipe": ["version": 1], "appearance": ["asset_url": "/derived.svg"]]
        let saved: JSONValue = ["active_template": "citadel", "templates": ["citadel": ["content": ["sections": []]]],
            "identity": ["motto": "Original", "crest": crest]]
        let draft = saved.replacingAdminField("active_template", "flagship")
            .replacingAdminField("identity", saved["identity"].replacingAdminField("motto", "New"))
        XCTAssertEqual(AlliancePresentationChange.edits(from: saved, to: draft), [
            ["type": "SetIdentity", "schema_version": 1, "value": ["motto": "New", "crest": ["kind": "composition", "recipe": ["version": 1]]]],
            ["type": "SelectTemplate", "template_id": "flagship"]])
    }

    @MainActor func testLegacyCrestPreviewUsesItsSymbolAndLayeredBlankRemainsBlank() {
        let recipe: JSONValue = ["version": 1, "symbol": "compass", "foreground": "#aaaaaa", "background": "#223344"]
        let identity: JSONValue = ["crest": ["kind": "composition", "recipe": recipe]]
        let catalog: JSONValue = ["symbols": [["id": "compass", "asset_url": "/v1/compass.svg"]]]
        let preview = AdminIdentityFields.appearance(identity: identity, catalog: catalog)["crest"]["appearance"]
        XCTAssertEqual(preview["asset_url"], "/v1/compass.svg")
        XCTAssertNil(preview.objectValue["layers"])
        let blank: JSONValue = ["crest": ["kind": "composition", "recipe": recipe.replacingAdminField("layers", [])]]
        XCTAssertEqual(AdminIdentityFields.appearance(identity: blank, catalog: catalog)["crest"]["appearance"]["layers"], [])
    }

    @MainActor func testRepeatedEditorRowsKeepBindingsAcrossRemovalAndRejectOldDraftEdits() {
        let editor = AdminArtworkEditor()
        let field = AdminArtworkEditor.RepeatFieldKey(template: "citadel", field: "sections")
        var rows: JSONValue = [["heading": "Same"], ["heading": "Same"]]
        let array = Binding(get: { rows }, set: { rows = $0 })
        let ids = editor.rowIDs(for: field, count: 2)
        let removed = editor.rowBinding(ids[0], field: field, array: array)
        let remaining = editor.rowBinding(ids[1], field: field, array: array)

        removed.wrappedValue = .null
        editor.appendRow(["heading": "New"], field: field, array: array)
        let updatedIDs = editor.rowIDs(for: field, count: 2)
        XCTAssertEqual(updatedIDs.first, ids[1])
        XCTAssertFalse(ids.contains(updatedIDs[1]))
        removed.wrappedValue = ["heading": "Late input"]
        remaining.wrappedValue = ["heading": "Edited"]
        XCTAssertEqual(rows, [["heading": "Edited"], ["heading": "New"]])

        editor.reset(.null)
        let resetIDs = editor.rowIDs(for: field, count: 2)
        XCTAssertTrue(Set(updatedIDs).isDisjoint(with: resetIDs))
        remaining.wrappedValue = .null
        XCTAssertEqual(rows.arrayValue.count, 2)
    }

    func testMediaInInactiveTemplateGalleryStillBlocksDeletion() {
        let presentation: JSONValue = ["active_template": "flagship", "templates": ["citadel": ["content":
            ["gallery": [["media_id": "used", "alt": "unused"]]]]]]
        XCTAssertTrue(AlliancePresentationChange.mediaUsed("used", in: presentation))
        XCTAssertFalse(AlliancePresentationChange.mediaUsed("unused", in: presentation))
    }
}
