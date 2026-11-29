import SwiftUI

struct ProductionSummary: View {
    let snapshot: DevelopmentSnapshot
    var body: some View {
        if snapshot.production != .null {
            DevelopSection(title: "Hourly production") {
                VStack(spacing: 12) {
                    ForEach(DevelopFormat.resources, id: \.self) { key in
                        let p = snapshot.production
                        let net = p["net_deuterium_per_hour"]
                        let raw = key == "deuterium"
                            ? net["magnitude"].stringValue.map { (net["sign"] == "Negative" ? "-" : "") + $0 }
                            : p["gross_per_hour"][key].stringValue
                        LabeledContent(key.capitalized) {
                            ResourceAmount(resource: key, amount: DevelopFormat.amount(raw) + "/h")
                        }
                    }
                    Divider()
                    LabeledContent("Energy supply / demand") {
                        let supply = DevelopFormat.amount(snapshot.production["energy_supply"].stringValue)
                        let demand = DevelopFormat.amount(snapshot.production["energy_demand"].stringValue)
                        ResourceAmount(resource: "energy", amount: "\(supply) / \(demand)")
                    }
                }.developPanel()
            }
        }
    }
}

struct ProductionSettingsScreen: View {
    @EnvironmentObject private var game: GameStore
    @State private var edits: [String: JSONValue] = [:]
    @State private var saving = false
    @State private var saved = false
    private var snapshot: DevelopmentSnapshot { .init(view: game.overview, body: game.selectedBody) }
    private var production: JSONValue { snapshot.production }
    private var editable: [String] { production["editable"].arrayValue.compactMap(\.stringValue) }
    private var changes: [String: JSONValue] {
        edits.filter { editable.contains($0.key) && $0.value != production["settings"][$0.key] }
    }
    var body: some View {
        DevelopPage(title: "Production settings") {
            ProductionSummary(snapshot: snapshot)
            if !editable.isEmpty {
                DevelopSection(title: "Operating capacity") {
                    VStack(spacing: 0) {
                        ForEach(editable, id: \.self) { key in
                            LabeledContent(DevelopFormat.label(key)) {
                                Picker(DevelopFormat.label(key), selection: Binding(
                                    get: { edits[key]?.intValue ?? production["settings"][key].intValue ?? 0 },
                                    set: {
                                        edits[key] = .int(Int64($0))
                                        saved = false
                                    }
                                )) {
                                    ForEach(Array(stride(from: 0, through: 100, by: 10)), id: \.self) {
                                        Text("\($0)%").tag($0)
                                    }
                                }.labelsHidden().pickerStyle(.menu)
                            }.frame(minHeight: 44)
                            if key != editable.last { Divider() }
                        }
                    }.developPanel()
                    if saved { Label("Production settings saved.", systemImage: "checkmark.circle").font(.subheadline) }
                    OrbitPrimaryButton(title: "Save settings", busy: saving) {
                        guard !saving else { return }
                        saving = true
                        Task { await save() }
                    }
                    .disabled(changes.isEmpty || saving || game.pendingCommand || game.isSubmitting)
                }
            } else {
                Text("There are no adjustable producers on this body.").foregroundStyle(OrbitPalette.muted)
            }
        }
    }

    @MainActor private func save() async {
        defer { saving = false }
        let submitted = changes
        guard !submitted.isEmpty, let revision = production["settings_revision"].stringValue else { return }
        var settings = production["settings"].objectValue
        settings.merge(submitted) { _, edited in edited }
        let origin = game.selectedBodyID
        do {
            _ = try await game.submit(command: ["type": "SetProduction", "body": .string(origin),
                                                "settings": .object(settings), "expected_settings_revision": .string(revision)])
            guard origin == game.selectedBodyID else { return }
            for (key, value) in submitted where edits[key] == value { edits.removeValue(forKey: key) }
            saved = edits.isEmpty
        } catch {
            game.report(error, operation: "Save production settings")
            if !game.pendingCommand { await game.refresh() }
        }
    }
}
