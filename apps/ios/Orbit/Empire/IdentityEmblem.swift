import SwiftUI

struct EmpireEmblemEditor: View {
    @EnvironmentObject private var game: GameStore
    let changed: () -> Void
    @State private var snapshot: JSONValue?
    @State private var draft: JSONValue?
    @State private var selectedID: String?
    @State private var busy = false
    @State private var problem = false
    @State private var confirmDelete = false
    @State private var message = ""
    @State private var catalogVersion = "4"
    @State private var reload = 0

    @Environment(\.scenePhase) private var phase
    private var library: JSONValue { snapshot?["library"] ?? .null }
    private var designs: [JSONValue] { library["designs"].arrayValue }
    private var selected: JSONValue? {
        designs.first { $0["id"].stringValue == selectedID } ?? designs.first { $0["id"] == library["equipped"] } ?? designs.first
    }
    private var design: JSONValue? { draft ?? selected }
    private var catalog: JSONValue {
        guard let snapshot else { return .null }
        // The server supplies access for this account, its permanent grants and this catalog.
        return ["symbols": .array(snapshot["catalog"].arrayValue.filter { $0["access"] == "available" }),
                "dyes": .array(snapshot["dyes"].arrayValue.filter { $0["availability"] == "available" }),
                "treatments": .array(snapshot["treatments"].arrayValue.filter { $0["availability"] == "available" })]
    }
    private func preview(_ recipe: JSONValue) -> JSONValue {
        let identity: JSONValue = ["crest": ["kind": "composition", "recipe": recipe]]
        return ["visual_identity": AdminIdentityFields.appearance(identity: identity, catalog: catalog)]
    }
    private func field(_ key: String) -> Binding<JSONValue> {
        Binding { design?[key] ?? .null } set: { value in
            guard let design else { return }
            draft = design.replacingAdminField(key, value)
            message = ""
        }
    }

    var body: some View {
        Form {
            if problem {
                Section { Button("Reload emblem library") { reload += 1 } }
                    .listRowBackground(OrbitPalette.panel)
            }
            if snapshot != nil {
                Section {
                    if !designs.isEmpty {
                        Picker("Saved designs", selection: Binding {
                            design?["revision"] == 0 ? "" : design?.allianceText("id") ?? ""
                        } set: { id in selectedID = id; draft = nil; message = "" }) {
                            if design?["revision"] == 0 { Text("New design").tag("") }
                            ForEach(designs, id: \.emblemID) { item in
                                Text(item.allianceText("name") + (item["id"] == library["equipped"] ? " · Equipped" : "")).tag(item.emblemID)
                            }
                        }
                    }
                    Button { create() } label: { Label("New design", systemImage: "plus") }
                        .disabled(problem || designs.count >= 32)
                } footer: {
                    Text("\(designs.count) / 32 saved designs · Editing a saved design updates every empire using it.")
                }.listRowBackground(OrbitPalette.panel)
                if let design {
                    Section {
                        HStack(spacing: 16) {
                            AllianceCrest(summary: preview(design["recipe"]), size: 58, animated: true)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(design.allianceText("name", fallback: "Your design")).font(.headline)
                                Text(draft != nil ? "Unsaved changes" : design["id"] == library["equipped"] ? "Equipped in this universe" : "Saved design")
                                    .font(.subheadline).foregroundStyle(.secondary)
                            }
                        }
                        TextField("Design name", text: field("name").adminString)
                        CrestRecipeFields(recipe: field("recipe"), catalog: catalog)
                    }.listRowBackground(OrbitPalette.panel)
                    Section {
                        if let draft {
                            Button("Save and equip") { Task { await perform(["type": "Save", "design": draft, "equip": true]) } }
                                .disabled(problem || !validName(draft.allianceText("name")) || !available(draft["recipe"]))
                            Button("Discard changes") { self.draft = nil }
                        } else {
                            Button("Equip design") { Task { await perform(["type": "Equip", "design_id": design["id"]]) } }
                                .disabled(problem || design["id"] == library["equipped"] || !available(design["recipe"]))
                            Button("Delete design", role: .destructive) { confirmDelete = true }
                                .disabled(problem)
                                .confirmationDialog("Delete this saved design?", isPresented: $confirmDelete, titleVisibility: .visible) {
                                    Button("Delete design", role: .destructive) { Task { await perform(["type": "Delete", "design_id": design["id"]]) } }
                                } message: { Text("This removes the design from your collection.") }
                        }
                        if !available(design["recipe"]) {
                            Text("This design uses unavailable elements. Choose an available symbol or keep the saved design.")
                                .font(.footnote).foregroundStyle(.secondary)
                        }
                    }.listRowBackground(OrbitPalette.panel)
                }
                if library["equipped"] != .null {
                    Button("Remove equipped emblem") { Task { await perform(["type": "Equip", "design_id": .null]) } }.disabled(problem)
                        .listRowBackground(OrbitPalette.panel)
                }
                if !message.isEmpty { Text(message).listRowBackground(OrbitPalette.panel) }
            } else if !problem { ProgressView("Loading your designs").listRowBackground(OrbitPalette.panel) }
        }
        .disabled(busy)
        .fleetList().navigationTitle("Empire emblem").navigationBarTitleDisplayMode(.inline)
        .task(id: "\(phase == .active)/\(reload)") {
            guard phase == .active else { return }
            while !Task.isCancelled {
                await perform(["type": "Load"])
                let expires = snapshot?["expires_at"].intValue.map(Double.init) ?? 0
                let delay = problem ? 30 : min(30, max(1, expires - game.serverNow.timeIntervalSince1970))
                do { try await Task.sleep(for: .seconds(delay)) } catch { return }
            }
        }
    }

    private func validName(_ name: String) -> Bool {
        !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && name.unicodeScalars.count <= 40 &&
            !name.unicodeScalars.contains { $0.properties.generalCategory == .control }
    }

    private func available(_ recipe: JSONValue) -> Bool {
        let symbols = Set(catalog["symbols"].arrayValue.map { $0.allianceText("id") })
        let layers = recipe["layers"].arrayValue
        if recipe["layers"] == .null && !symbols.contains(recipe.allianceText("symbol")) { return false }
        let byID = Dictionary(catalog["symbols"].arrayValue.map { ($0.allianceText("id"), $0) }, uniquingKeysWith: { a, _ in a })
        let advanced = layers.contains { byID[$0.allianceText("symbol")]?["group"] == "stripes" || $0["color"] != recipe["foreground"] }
        let permanent = library.adminStrings("permanent_symbols")
        let permanentlyUsable = recipe["version"] == 3 && layers.allSatisfy {
            let id = $0.allianceText("symbol")
            return byID[id]?["supporter"] == false || permanent.contains(id)
        }
        if advanced && !permanentlyUsable && snapshot?["policy"] != "unrestricted" && snapshot?["composition_access"] != "available" {
            return false
        }
        guard layers.allSatisfy({ symbols.contains($0.allianceText("symbol")) }) else { return false }
        let dyes = Set(catalog["dyes"].arrayValue.map { "dye:" + $0.allianceText("id") })
        let colors = [recipe.allianceText("background"), recipe.allianceText("foreground")] + layers.map { $0.allianceText("color") }
        let treatments = Set(catalog["treatments"].arrayValue.map { $0.allianceText("id") })
        return colors.allSatisfy { !$0.hasPrefix("dye:") || dyes.contains($0) } &&
            [recipe["finish"], recipe["effect"]].allSatisfy { $0.stringValue.map(treatments.contains) ?? true }
    }

    private func create() {
        var recipe: JSONValue = ["version": 1, "symbol": "compass", "foreground": "#cbb68d", "background": "#152b40"]
        if let symbol = catalog["symbols"].arrayValue.first(where: { $0["group"] == "center" }) {
            let dyes = catalog["dyes"].arrayValue
            let foreground = dyes.first { $0["color"] == "#cbb68d" } ?? dyes.first
            let background = dyes.first { $0["color"] == "#152b40" } ?? dyes.dropFirst().first
            if let foreground, let background {
                recipe = recipe.replacingAdminField("foreground", .string("dye:" + foreground.allianceText("id")))
                    .replacingAdminField("background", .string("dye:" + background.allianceText("id")))
            }
            recipe = recipe.replacingAdminField("version", dyes.isEmpty ? 2 : 3)
                .replacingAdminField("layers", [["symbol": symbol["id"], "color": recipe["foreground"]]])
        }
        draft = ["id": .string(UUID().uuidString.lowercased()), "revision": 0, "name": "My insignia", "recipe": recipe]
        message = ""
    }

    private func perform(_ action: JSONValue) async {
        guard !busy else { return }
        let previous = game.issue
        let operation = "Empire emblem · \(action.allianceText("type"))"
        busy = true
        defer { busy = false }
        do {
            let result: JSONValue
            do { result = try await game.read("insignias", fields: ["action": action], headers: ["X-Orbit-Catalog": catalogVersion]) }
            catch let failure as OrbitFailure where action["type"] == "Load" && failure.status == 409 && catalogVersion == "4" {
                result = try await game.read("insignias", fields: ["action": action], headers: ["X-Orbit-Catalog": "3"])
                catalogVersion = "3"
            }
            try Task.checkCancellation()
            guard case .array = result["catalog"], case .array = result["library"]["designs"] else {
                throw OrbitFailure.invalid("ios.empire.emblem.library", "Insignia response omitted catalog or saved designs")
            }
            game.clearRecovered(previous, operations: operation)
            snapshot = result
            problem = false
            guard action["type"] != "Load" else {
                // A saved mutation can land even if the response was lost. Preserve the draft
                // only when the server still has a different revision or different content.
                if let draft, let saved = result["library"]["designs"].arrayValue.first(where: { $0["id"] == draft["id"] }),
                   (saved["revision"].intValue ?? 0) > (draft["revision"].intValue ?? 0),
                   saved["recipe"] == draft["recipe"], saved["name"] == draft["name"], result["library"]["equipped"] == saved["id"] {
                    selectedID = saved.emblemID
                    self.draft = nil
                    message = "Design saved and equipped."
                    changed()
                }
                return
            }
            if action["type"] == "Save" { selectedID = action["design"]["id"].stringValue; message = "Design saved and equipped." }
            else if action["type"] == "Delete" { selectedID = nil; message = "Design deleted." }
            else { message = action["design_id"] == .null ? "Emblem removed." : "Design equipped." }
            draft = nil
            changed()
        } catch {
            guard !Task.isCancelled else { return }
            problem = true
            game.report(error, operation: operation)
        }
    }
}

private extension JSONValue {
    var emblemID: String { allianceText("id") }
}
