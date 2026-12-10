import SwiftUI

/// A hangar shortcut to equipping an empire design. Full composition lives in Empire.
struct ShipyardEmblemChooser: View {
    @EnvironmentObject private var game: GameStore
    let close: (Bool) -> Void
    @State private var state: JSONValue = .null
    @State private var selected: JSONValue = .null
    @State private var busy = false
    @State private var issue: OrbitFailure?
    @State private var details: OrbitFailure?
    @State private var version = "4"
    @State private var newDesignID = UUID().uuidString.lowercased()

    private var designs: [JSONValue] { state["library"]["designs"].arrayValue }
    private var symbols: [JSONValue] {
        state["catalog"].arrayValue.filter { ($0["group"].stringValue ?? "legacy") == "legacy" && $0["access"] == "available" }
    }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 12) {
                ShipyardBackButton(title: "Appearance") { close(false) }.disabled(busy)
                Text("Empire emblem").font(.system(.largeTitle, design: .serif, weight: .semibold))
                Text("This emblem identifies your empire and appears on every hull that displays it.")
                    .font(.subheadline).foregroundStyle(OrbitPalette.muted)
                if !designs.isEmpty {
                    Text("Saved emblems").font(.headline)
                    ForEach(Array(designs.enumerated()), id: \.offset) { _, design in
                        choice(design, action: ["type": "Equip", "design_id": design["id"]])
                    }
                }
                let available = symbols.filter { symbol in
                    !designs.contains { $0["recipe"] == standardRecipe(symbol) }
                }
                if !available.isEmpty && designs.count < 32 {
                    Text("Standard emblems").font(.headline)
                    ForEach(Array(available.enumerated()), id: \.offset) { _, symbol in
                        let design: JSONValue = ["id": .string(newDesignID), "name": symbol["name"], "revision": 0, "recipe": standardRecipe(symbol)]
                        choice(design, action: ["type": "Save", "design": design, "equip": true])
                    }
                }
                if state == .null && issue == nil {
                    Text("Loading emblems…").foregroundStyle(OrbitPalette.muted)
                }
                if let issue {
                    Text(issue.message).font(.subheadline)
                    HStack {
                        Button("Details") { details = issue }
                        Button("Reload") { Task { await perform(["type": "Load"]) } }
                    }.buttonStyle(ShipyardButtonStyle())
                }
                Button {
                    Task { await perform(selected) }
                } label: {
                    Text(busy ? "Checking…" : "Equip empire emblem").frame(maxWidth: .infinity)
                }.buttonStyle(ShipyardButtonStyle(primary: true)).disabled(busy || selected == .null)
            }.padding(16).frame(maxWidth: 540).frame(maxWidth: .infinity)
        }
        .background(OrbitPalette.background)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape) { if !busy { close(false) } }
        .task { await perform(["type": "Load"]) }
        .sheet(item: $details) { OrbitFailureDetails(issue: $0) }
    }

    private func standardRecipe(_ symbol: JSONValue) -> JSONValue {
        ["version": 1, "symbol": symbol["id"], "foreground": "#cbb68d", "background": "#152b40"]
    }

    private func choice(_ design: JSONValue, action: JSONValue) -> some View {
        let catalog: JSONValue = ["symbols": state["catalog"], "dyes": state["dyes"], "treatments": state["treatments"]]
        let identity: JSONValue = ["crest": ["kind": "composition", "recipe": design["recipe"]]]
        let equipped = state["library"]["equipped"] == design["id"]
        let marked = selected == action
        return Button {
            selected = action
        } label: {
            HStack(spacing: 10) {
                ShipyardEmblemBadge(emblem: AdminIdentityFields.appearance(identity: identity, catalog: catalog)["crest"]["appearance"], size: 34)
                Text(design["name"].stringValue ?? "Emblem").font(.system(.headline, design: .serif))
                Spacer()
                if equipped { Text("Equipped").font(.footnote).foregroundStyle(OrbitPalette.gold) }
                if marked { Image(systemName: "checkmark").foregroundStyle(OrbitPalette.ice) }
            }.padding(.horizontal, 12).frame(minHeight: 54).contentShape(Rectangle())
                .background(ShipyardPlate().fill(OrbitPalette.panel))
                .overlay { ShipyardPlate().stroke(marked ? OrbitPalette.ice : OrbitPalette.muted.opacity(0.28), lineWidth: marked ? 2 : 1) }
        }.buttonStyle(.plain).disabled(busy || equipped)
            .accessibilityAddTraits(marked ? .isSelected : [])
    }

    private func perform(_ action: JSONValue) async {
        guard !busy, action != .null else { return }
        busy = true
        defer { busy = false }
        do {
            let response: JSONValue
            do {
                response = try await game.read("insignias", fields: ["action": action], headers: ["X-Orbit-Catalog": version])
            } catch let error as OrbitFailure where error.status == 409 && version == "4" && action["type"] == "Load" {
                version = "3"
                response = try await game.read("insignias", fields: ["action": action], headers: ["X-Orbit-Catalog": version])
            }
            try Task.checkCancellation()
            guard case .array = response["library"]["designs"], case .array = response["catalog"] else {
                throw OrbitFailure.invalid("ios.shipyard.emblem.library", "Insignia response omitted the design library or symbol catalog.")
            }
            state = response
            issue = nil
            let id = selected["type"] == "Save" ? selected["design"]["id"] : selected["design_id"]
            if id != .null && state["library"]["equipped"] == id { close(true) }
        } catch {
            if !Task.isCancelled { issue = .describe(error, operation: "Shipyard empire emblem · \(action["type"].stringValue ?? "unknown")") }
        }
    }
}
