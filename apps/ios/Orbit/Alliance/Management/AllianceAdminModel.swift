import Foundation

extension JSONValue {
    func adminStrings(_ key: String) -> Set<String> { Set(self[key].arrayValue.compactMap(\.stringValue)) }
    func replacingAdminField(_ key: String, _ value: JSONValue?) -> Self {
        var object = objectValue
        object[key] = value
        return .object(object)
    }
}

enum AllianceAuthority {
    static let permissions = [
        ("ViewMembers", "View roster"), ("ViewActivity", "View member activity"),
        ("ViewApplications", "View applications"), ("ProcessApplications", "Accept and reject applications"),
        ("EditProfile", "Edit alliance profile"), ("ManageRecruitment", "Manage recruitment"),
        ("PublishPosts", "Publish notices"), ("SendCircular", "Send alliance circulars"),
        ("ManagePosts", "Manage other players’ notices"), ("PinPosts", "Pin notices"),
        ("ManageRoles", "Manage roles"), ("AssignRoles", "Assign roles"),
        ("KickMembers", "Remove members"), ("ViewAudit", "View audit history"),
        ("ManageWars", "Manage wars and peace")
    ]

    static func dependencies(_ permissions: Set<String>) -> Bool {
        (!permissions.contains("ViewActivity") || permissions.contains("ViewMembers")) &&
        (!permissions.contains("ProcessApplications") || permissions.contains("ViewApplications"))
    }

    static func canEdit(_ role: JSONValue, detail: JSONValue) -> Bool {
        role.adminStrings("permissions").union(role.adminStrings("grantable_permissions"))
            .isSubset(of: detail.adminStrings("grantable_permissions"))
    }

    static func canAffect(_ member: JSONValue, detail: JSONValue, player: String) -> Bool {
        guard member["player"] != .null, member["player"] != detail["leader"] else { return false }
        if detail.allianceText("leader") == player { return true }
        let granted = detail.adminStrings("grantable_permissions")
        let authority = detail.adminStrings("permissions").union(granted)
        let held = member.adminStrings("roles")
        let roles = detail["roles"].arrayValue
        guard held.isSubset(of: Set(roles.map { $0.allianceText("id") })) else { return false }
        return roles.filter { held.contains($0.allianceText("id")) || $0["is_default"] == true }.allSatisfy {
            $0.adminStrings("permissions").isSubset(of: authority) && $0.adminStrings("grantable_permissions").isSubset(of: granted)
        }
    }
}

enum AlliancePresentationChange {
    static func edits(from saved: JSONValue, to draft: JSONValue) -> [JSONValue] {
        var changes = [JSONValue]()
        for (field, action) in [("identity", "SetIdentity"), ("hall", "SetHall")] where saved[field] != draft[field] {
            var value = draft[field]
            if field == "identity", value["crest"]["kind"] == "composition" {
                value = value.replacingAdminField("crest", ["kind": "composition", "recipe": value["crest"]["recipe"]])
            }
            changes.append(["type": .string(action), "schema_version": 1, "value": value])
        }
        for (id, document) in draft["templates"].objectValue.sorted(by: { $0.key < $1.key })
            where document != saved["templates"][id] {
            changes.append(["type": "SetTemplateDocument", "template_id": .string(id), "document": document])
        }
        if saved["active_template"] != draft["active_template"] {
            changes.append(["type": "SelectTemplate", "template_id": draft["active_template"]])
        }
        return changes
    }

    static func applying(_ edits: [JSONValue], to saved: JSONValue) -> JSONValue {
        var result = saved
        for edit in edits {
            switch edit["type"] {
            case "SetIdentity": result = result.replacingAdminField("identity", edit["value"])
            case "SetHall": result = result.replacingAdminField("hall", edit["value"])
            case "SelectTemplate": result = result.replacingAdminField("active_template", edit["template_id"])
            case "SetTemplateDocument":
                let documents = result["templates"].replacingAdminField(edit.allianceText("template_id"), edit["document"])
                result = result.replacingAdminField("templates", documents)
            default: break
            }
        }
        return result
    }

    static func placement(_ id: String) -> JSONValue {
        ["media_id": .string(id), "x": 50, "y": 50, "mobile_x": .null, "mobile_y": .null, "alt": ""]
    }

    static func placements(of id: String, in value: JSONValue) -> [String] {
        var labels = [String]()
        if mediaUsed(id, in: value["identity"]["crest"]) { labels.append("Alliance crest") }
        if mediaUsed(id, in: value["identity"]["banner"]) { labels.append("Shared banner") }
        if mediaUsed(id, in: value["hall"]["background"]) { labels.append("Hall background") }
        for (key, doc) in value["templates"].objectValue.sorted(by: { $0.key < $1.key }) where mediaUsed(id, in: doc["content"]) {
            labels.append(key.capitalized + " template")
        }
        return labels
    }

    static func mediaUsed(_ id: String, in value: JSONValue) -> Bool {
        switch value {
        case .object(let object):
            return object["media_id"] == .string(id) || object.values.contains { mediaUsed(id, in: $0) }
        case .array(let items): return items.contains { mediaUsed(id, in: $0) }
        default: return false
        }
    }
}
