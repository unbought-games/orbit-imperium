import SwiftUI

struct ShipPaintLibrary: View {
    let state: JSONValue
    let draft: ShipPaintDraft
    let resetAvailable: Bool
    let choose: (ShipPaintDraft) -> Void
    let rename: (String) -> Void
    let reset: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Design library").font(.system(.title3, design: .serif, weight: .semibold))
            TextField("Design name", text: Binding(get: { draft.name }, set: rename))
                .textFieldStyle(.plain).accessibilityLabel("Design name")
                .padding(.horizontal, 10).frame(minHeight: 44)
                .background(ShipyardPlate().fill(OrbitPalette.background))
                .overlay { ShipyardPlate().stroke(OrbitPalette.muted.opacity(0.34), lineWidth: 1) }
            let skins = state["catalog"].arrayValue.filter { $0["target"] == .string(draft.target) }
            if skins.count > 1 || !skins.contains(where: { $0["id"] == draft.recipe["skin_id"] && $0["available"] == true }) {
                Text("Ship skin").font(.footnote).foregroundStyle(OrbitPalette.muted)
                ForEach(Array(skins.enumerated()), id: \.offset) { _, skin in
                    Button {
                        var next = draft
                        next.paint("skin_id", value: skin["id"])
                        next.paint("package_revision", value: skin["package_revision"])
                        choose(next)
                    } label: {
                        HStack {
                            Text(skin["name"].stringValue ?? "Ship skin")
                            Spacer()
                            if skin["id"] == draft.recipe["skin_id"] { Image(systemName: "checkmark") }
                        }.frame(minHeight: 44)
                    }.buttonStyle(.plain).disabled(skin["available"] != true)
                }
            }
            ForEach(Array(state["library"].arrayValue.filter { $0["target"] == .string(draft.target) }.enumerated()), id: \.offset) { _, item in
                if let saved = ShipPaintDraft(design: item) {
                    Button {
                        choose(saved)
                    } label: {
                        HStack {
                            Text(saved.name)
                            Spacer()
                            Text("v\(saved.revision)").font(.caption.monospacedDigit())
                            if saved == draft { Image(systemName: "checkmark") }
                        }.frame(minHeight: 44)
                    }.buttonStyle(.plain)
                }
            }
            Button("Make a copy") {
                var copy = draft
                copy.id = ""
                copy.name = String((draft.name + " copy").prefix(40))
                choose(copy)
            }.buttonStyle(ShipyardButtonStyle())
            if resetAvailable {
                Button("Use standard appearance", action: reset).buttonStyle(ShipyardButtonStyle())
            }
        }.padding(12)
            .background(ShipyardPlate().fill(OrbitPalette.panel))
            .overlay { ShipyardPlate().stroke(OrbitPalette.muted.opacity(0.3), lineWidth: 1) }
    }

    static func stageLabel(_ stage: String) -> String {
        switch stage {
        case "queued": "Artwork queued"
        case "rendering", "preparing": "Rendering fleet artwork"
        case "ready": "Fleet artwork ready"
        case "failed": "Artwork couldn’t be rendered"
        case "canceled": "Render canceled"
        case "superseded": "Replaced by a newer design"
        default: "Checking fleet artwork"
        }
    }
}
