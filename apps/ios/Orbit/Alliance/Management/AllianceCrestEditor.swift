import SwiftUI

struct AdminIdentityFields: View {
    @ObservedObject var editor: AdminArtworkEditor
    let summary: JSONValue
    private var identity: Binding<JSONValue> { $editor.draft.adminField("identity") }
    private var crest: JSONValue { identity.wrappedValue["crest"] }
    private var recipe: JSONValue { crest["recipe"] }
    var body: some View {
        Section("Alliance style") {
            AdminTextField(label: "Motto", text: identity.adminField("motto").adminString, limit: 160)
            CrestColorField(title: "Primary color", value: identity.adminField("primary").adminString, dyes: editor.catalog["dyes"].arrayValue, theme: true)
            CrestColorField(title: "Secondary color", value: identity.adminField("secondary").adminString, dyes: editor.catalog["dyes"].arrayValue, theme: true)
        }
        Section("Crest") {
            HStack {
                AllianceCrest(summary: summary.replacingAdminField("visual_identity", Self.appearance(identity: identity.wrappedValue, catalog: editor.catalog)), size: 60)
                AdminMenu(label: "Source", selection: Binding { crest.allianceText("kind") } set: { kind in
                    if kind == "upload", let first = editor.ready.first { setUpload(first.allianceText("id")) }
                    else { setRecipe(["version": 1, "symbol": "compass", "background": "#152b40", "foreground": identity.wrappedValue["primary"]]) }
                }, options: [("composition", "Emblem")] + (editor.ready.isEmpty ? [] : [("upload", "Image")]))
            }
            if crest["kind"] == "upload" {
                AdminMenu(label: "Crest image", selection: Binding { crest.allianceText("media_id") } set: { setUpload($0) },
                          options: editor.ready.map { ($0.allianceText("id"), $0.allianceText("filename")) })
            } else {
                CrestRecipeFields(recipe: Binding(get: { recipe }, set: setRecipe), catalog: editor.catalog)
            }
        }
        AdminImagePlacement(label: "Alliance banner", value: identity.adminField("banner"), editor: editor)
    }
    private func setUpload(_ id: String) { identity.adminField("crest").wrappedValue = ["kind": "upload", "media_id": .string(id)] }
    private func setRecipe(_ next: JSONValue) { identity.adminField("crest").wrappedValue = ["kind": "composition", "recipe": next] }
    static func appearance(identity: JSONValue, catalog: JSONValue) -> JSONValue {
        let crest = identity["crest"], recipe = crest["recipe"]
        guard crest["kind"] == "composition" else { return identity }
        func color(_ raw: JSONValue) -> JSONValue {
            guard let id = raw.stringValue, id.hasPrefix("dye:") else { return raw }
            return catalog["dyes"].arrayValue.first { $0.allianceText("id") == String(id.dropFirst(4)) }?["color"] ?? raw
        }
        func asset(_ symbol: JSONValue) -> JSONValue { catalog["symbols"].arrayValue.first { $0["id"] == symbol }?["asset_url"] ?? .null }
        func treatment(_ key: String) -> JSONValue { catalog["treatments"].arrayValue.first { $0["id"] == recipe[key] } ?? .null }
        var appearance: JSONValue = ["recipe": recipe, "asset_url": asset(recipe["symbol"]),
            "rendering": ["foreground": color(recipe["foreground"]), "background": color(recipe["background"]),
                          "finish": treatment("finish"), "effect": treatment("effect")]]
        if case .array(let layers) = recipe["layers"] {
            appearance = appearance.replacingAdminField("layers", .array(layers.map {
                ["symbol": $0["symbol"], "asset_url": asset($0["symbol"]), "color": color($0["color"])]
            }))
        }
        return identity.replacingAdminField("crest", crest.replacingAdminField("appearance", appearance))
    }
}

struct CrestRecipeFields: View {
    @Binding var recipe: JSONValue
    let catalog: JSONValue
    private var symbols: [JSONValue] { catalog["symbols"].arrayValue }
    private var dyes: [JSONValue] { catalog["dyes"].arrayValue }
    private var layers: [JSONValue] { recipe["layers"].arrayValue }
    private var layered: Bool { recipe.objectValue["layers"] != nil }
    private let groups = ["stripes", "center", "accents"]
    var body: some View {
        if !layered {
            AdminMenu(label: "Symbol", selection: recipeBinding("symbol"),
                      options: symbols.filter { ($0["group"].stringValue ?? "legacy") == "legacy" }.map { ($0.allianceText("id"), $0.allianceText("name")) })
            color("Symbol color", value: recipeBinding("foreground"))
            color("Background", value: recipeBinding("background"))
            treatments
            Button("Build a layered emblem") {
                let center = symbols.first { $0["group"] == "center" }
                let layer: [JSONValue] = center.map { [["symbol": $0["id"], "color": recipe["foreground"]]] } ?? []
                setRecipe(recipe.replacingAdminField("version", dyes.isEmpty ? 2 : 3).replacingAdminField("symbol", "compass").replacingAdminField("layers", .array(layer)))
            }
        } else {
            AdminMenu(label: "Background shape", selection: recipeBinding("shape", fallback: "shield"),
                      options: [("shield", "Shield"), ("circle", "Circle"), ("rounded_square", "Rounded square"), ("diamond", "Diamond"), ("hexagon", "Hexagon")])
            ForEach(groups, id: \.self) { group in groupEditor(group) }
            color("Background", value: recipeBinding("background"))
            treatments
            Button("Shuffle emblem") { shuffle() }
            Button("Clear elements") { setRecipe(recipe.replacingAdminField("layers", [])) }
        }
    }
    @ViewBuilder private var treatments: some View {
        let treatments = catalog["treatments"].arrayValue
        ForEach(["finish", "effect"], id: \.self) { family in
            let items = treatments.filter { ($0["family"] == "finish") == (family == "finish") && $0["surfaces"].arrayValue.contains("emblem") }
            if !items.isEmpty {
                AdminMenu(label: family.capitalized, selection: recipeBinding(family),
                          options: [("", "None")] + items.map { ($0.allianceText("id"), $0.allianceText("name")) })
            }
        }
    }
    private func groupOf(_ symbol: JSONValue) -> String { symbols.first { $0["id"] == symbol }?.allianceText("group") ?? "" }
    private func groupEditor(_ group: String) -> some View {
        let held = layers.filter { groupOf($0["symbol"]) == group }
        return DisclosureGroup {
            AdminRows(items: symbols.filter { $0["group"] == .string(group) }) { symbol in
                Toggle(symbol.allianceText("name"), isOn: Binding { held.contains { $0["symbol"] == symbol["id"] } } set: { on in
                    var next = layers.filter { $0["symbol"] != symbol["id"] }
                    if on {
                        if held.count >= (group == "stripes" ? 2 : 1), let first = held.first { next.removeAll { $0["symbol"] == first["symbol"] } }
                        next.append(["symbol": symbol["id"], "color": held.first?["color"] ?? recipe["foreground"]])
                    }
                    updateLayers(next)
                })
            }
            if !held.isEmpty {
                color("Color", value: Binding { held.first?.allianceText("color") ?? "" } set: { color in
                    updateLayers(layers.map { groupOf($0["symbol"]) == group ? $0.replacingAdminField("color", .string(color)) : $0 })
                })
            }
        } label: {
            let names = held.compactMap { layer in symbols.first(where: { $0["id"] == layer["symbol"] })?.allianceText("name") }
            VStack(alignment: .leading) {
                Text(group.capitalized)
                Text(names.isEmpty ? "None" : names.joined(separator: ", ")).font(.footnote).foregroundStyle(.secondary)
            }
        }
    }
    private func setRecipe(_ next: JSONValue) { recipe = next }
    private func updateLayers(_ next: [JSONValue]) {
        setRecipe(recipe.replacingAdminField("layers", .array(groups.flatMap { group in next.filter { groupOf($0["symbol"]) == group } }))
            .replacingAdminField("version", dyes.isEmpty && recipe["version"] != 3 ? 2 : 3))
    }
    private func shuffle() {
        let next: [JSONValue] = groups.flatMap { group -> [JSONValue] in
            let choices = symbols.filter { $0["group"] == .string(group) }.shuffled().prefix(group == "stripes" ? Int.random(in: 0...2) : 1)
            let tone = dyes.randomElement().map { JSONValue.string("dye:" + $0.allianceText("id")) } ?? .string(["#f3eee3", "#245d83", "#e6b859", "#9a4240", "#66adba"].randomElement()!)
            return choices.map { ["symbol": $0["id"], "color": tone] }
        }
        updateLayers(next)
    }
    private func recipeBinding(_ key: String, fallback: String = "") -> Binding<String> {
        Binding { recipe[key].stringValue ?? fallback } set: { value in
            var next = recipe.replacingAdminField(key, value.nonemptyAdmin.map(JSONValue.string))
            if value.hasPrefix("dye:") || key == "finish" || key == "effect" { next = next.replacingAdminField("version", 3) }
            setRecipe(next)
        }
    }
    private func color(_ title: String, value: Binding<String>) -> some View {
        CrestColorField(title: title, value: value, dyes: dyes)
    }
}

private struct CrestColorField: View {
    let title: String
    @Binding var value: String
    let dyes: [JSONValue]
    var theme = false
    var body: some View {
        if dyes.isEmpty {
            ColorPicker(title, selection: Binding { Self.colorFromHex(value) } set: { color in
                var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
                if UIColor(color).getRed(&r, green: &g, blue: &b, alpha: &a) {
                    value = String(format: "#%02x%02x%02x", Int((255*r).rounded()), Int((255*g).rounded()), Int((255*b).rounded()))
                }
            }, supportsOpacity: false)
        } else {
            let choices = dyes.filter { !theme || $0["access"] == "free" }
            let raw = value
            let current = raw.hasPrefix("dye:") ? dyes.first { $0.allianceText("id") == String(raw.dropFirst(4)) }?.allianceText("color") : raw
            Picker(selection: $value) {
                if !choices.contains(where: { theme ? $0.allianceText("color") == raw : "dye:" + $0.allianceText("id") == raw }) {
                    Text(current?.uppercased() ?? "Saved dye unavailable").tag(raw)
                }
                AdminRows(items: choices) { dye in
                    Text(dye.allianceText("name")).tag(theme ? dye.allianceText("color") : "dye:" + dye.allianceText("id"))
                }
            } label: {
                HStack {
                    if let current {
                        Circle().fill(Self.colorFromHex(current)).overlay { Circle().stroke(.white.opacity(0.5), lineWidth: 1) }
                            .frame(width: 16, height: 16).accessibilityHidden(true)
                    }
                    Text(title)
                }
            }
        }
    }
    private static func colorFromHex(_ value: String) -> Color {
        guard value.hasPrefix("#"), let rgb = Int(value.dropFirst(), radix: 16) else { return OrbitPalette.gold }
        return Color(red: Double((rgb >> 16) & 255)/255, green: Double((rgb >> 8) & 255)/255, blue: Double(rgb & 255)/255)
    }
}
