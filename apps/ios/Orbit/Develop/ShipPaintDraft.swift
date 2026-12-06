import Foundation

struct ShipPaintDraft: Equatable {
    var id: String
    var name: String
    let target: String
    let revision: Int
    var recipe: JSONValue

    init?(design: JSONValue) {
        guard let id = design["id"].stringValue, let name = design["name"].stringValue,
              let target = design["target"].stringValue, let revision = design["revision"].intValue,
              design["recipe"]["version"] == 1 else { return nil }
        self.id = id
        self.name = name
        self.target = target
        self.revision = revision
        recipe = design["recipe"]
    }

    static func initial(_ target: String, state: JSONValue, equipment: JSONValue) -> Self? {
        let library = state["library"].arrayValue
        if let saved = library.first(where: {
            $0["target"] == .string(target) && $0["id"] == equipment["design_id"] && $0["revision"] == equipment["design_revision"]
        }) { return Self(design: saved) }
        guard let skin = state["catalog"].arrayValue.first(where: { $0["target"] == .string(target) && $0["available"] == true }) else { return nil }
        let dyes = state["dyes"].arrayValue.filter { $0["availability"] == "available" }
        guard let first = dyes.first else { return nil }
        let orbitBase = skin["id"].stringValue?.hasPrefix("orbit-base-") == true
        let primary = orbitBase ? dyes.first { $0["id"] == "free-steel" } : nil
        let accent = orbitBase ? dyes.first { $0["id"] == "free-gold" } : nil
        let recipe: JSONValue = ["version": 1, "skin_id": skin["id"], "package_revision": skin["package_revision"],
                                 "primary": (primary ?? first)["id"], "accent": (accent ?? dyes.dropFirst().first ?? first)["id"],
                                 "emblem": ["treatment": "full", "placement": "paired"]]
        return Self(design: ["id": "", "name": .string("\(DevelopFormat.label(target)) design"), "target": .string(target), "revision": 0, "recipe": recipe])
    }

    mutating func paint(_ key: String, value: JSONValue) {
        var fields = recipe.objectValue
        fields[key] = value
        recipe = .object(fields)
    }

    func problem(in state: JSONValue) -> String? {
        let title = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty, title.unicodeScalars.count <= 40, !title.unicodeScalars.contains(where: { $0.properties.generalCategory == .control }) else { return "Give the design a name of 1–40 characters." }
        guard state["catalog"].arrayValue.contains(where: {
            $0["target"] == .string(target) && $0["id"] == recipe["skin_id"] && $0["package_revision"] == recipe["package_revision"] && $0["available"] == true
        }) else { return "Choose an available skin to save this design." }
        for channel in ["primary", "accent"] where !state["dyes"].arrayValue.contains(where: { $0["id"] == recipe[channel] && $0["availability"] == "available" }) {
            return "Choose an available \(channel) dye to save this design."
        }
        return nil
    }

    func isSaved(in state: JSONValue) -> Bool {
        state["library"].arrayValue.contains { Self(design: $0) == self }
    }

    func saveAction(id newID: String, head: Int, equipmentRevision: Int) -> JSONValue {
        let design: JSONValue = ["id": .string(id.isEmpty ? newID : id), "name": .string(name.trimmingCharacters(in: .whitespacesAndNewlines)),
                                 "target": .string(target), "revision": .int(Int64(head)), "recipe": recipe]
        return ["type": "Save", "design": design, "equip": true, "expected_equipment_revision": .int(Int64(equipmentRevision))]
    }

    func head(in state: JSONValue) -> Int {
        guard !id.isEmpty else { return 0 }
        return state["library"].arrayValue.filter { $0["id"] == .string(id) }.compactMap { $0["revision"].intValue }.max() ?? revision
    }
}
