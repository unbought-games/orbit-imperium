import SwiftUI

struct ShipPaintControls: View {
    let draft: ShipPaintDraft
    let state: JSONValue
    @Binding var channel: String
    let edit: (String, JSONValue) -> Void
    @State private var extended = false
    @State private var lockHint: String?
    @Environment(\.dynamicTypeSize) private var typeSize

    private var dyes: [JSONValue] { state["dyes"].arrayValue }
    private var palettes: [String] {
        dyes.reduce(into: []) { names, dye in
            let name = dye["palette_id"].stringValue ?? ""
            if !names.contains(name) { names.append(name) }
        }
    }
    private var selected: JSONValue { dyes.first { $0["id"] == draft.recipe[channel] } ?? .null }
    private var displayedPalettes: [String] {
        guard !extended else { return palettes }
        let current = selected["palette_id"].stringValue ?? ""
        return palettes.filter { $0 == current }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 5) {
                ForEach(["primary", "accent"], id: \.self) { name in
                    Button {
                        channel = name
                        lockHint = nil
                    } label: {
                        HStack(spacing: 7) {
                            let dye = dyes.first { $0["id"] == draft.recipe[name] }
                            Circle().fill(Self.color(dye?["color"].stringValue)).frame(width: 10, height: 10)
                            Text(name.capitalized).font(.system(.headline, design: .serif))
                        }.frame(maxWidth: .infinity, minHeight: 44)
                            .background(ShipyardPlate().fill(name == channel ? OrbitPalette.ice.opacity(0.12) : OrbitPalette.panel))
                            .overlay { ShipyardPlate().stroke(name == channel ? OrbitPalette.ice : OrbitPalette.muted.opacity(0.3), lineWidth: name == channel ? 1.5 : 1) }
                    }.buttonStyle(.plain).accessibilityLabel("\(name.capitalized) paint").accessibilityAddTraits(name == channel ? .isSelected : [])
                }
            }
            ForEach(displayedPalettes, id: \.self) { group in
                VStack(alignment: .leading, spacing: 2) {
                    HStack(alignment: .firstTextBaseline) {
                        Text(group.isEmpty ? "Standard dyes" : DevelopFormat.label(group.replacingOccurrences(of: "-", with: " ")))
                            .font(.footnote.weight(.medium)).foregroundStyle(OrbitPalette.muted)
                        Spacer(minLength: 4)
                        if group == (selected["palette_id"].stringValue ?? "") {
                            Text(selected["name"].stringValue ?? "Unavailable dye").font(.footnote.weight(.bold))
                        }
                    }
                    let rows = dyes.filter { ($0["palette_id"].stringValue ?? "") == group }
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: typeSize.isAccessibilitySize ? 48 : 44), spacing: 2)], spacing: 1) {
                        ForEach(rows, id: \.shipPaintID) { dye in swatch(dye) }
                    }
                }.padding(.horizontal, 7).padding(.vertical, 7)
                    .background(ShipyardPlate().fill(OrbitPalette.panel.opacity(0.78)))
                    .overlay { ShipyardPlate().stroke(OrbitPalette.muted.opacity(0.24), lineWidth: 1) }
            }
            if palettes.count > 1 {
                Button {
                    extended.toggle()
                    lockHint = nil
                } label: {
                    Label(extended ? "Fewer palettes" : "More palettes", systemImage: extended ? "chevron.up" : "chevron.down")
                        .font(.footnote.weight(.semibold)).frame(minHeight: 44)
                }.buttonStyle(.plain).foregroundStyle(OrbitPalette.ice)
            }
            if let lockHint { Text(lockHint).font(.footnote).foregroundStyle(OrbitPalette.gold) }
        }
    }

    private func swatch(_ dye: JSONValue) -> some View {
        let chosen = dye["id"] == draft.recipe[channel]
        let unlocked = dye["availability"] == "available"
        let name = dye["name"].stringValue ?? "Dye"
        return Button {
            if unlocked {
                edit(channel, dye["id"])
                lockHint = nil
            } else {
                switch (dye["availability"].stringValue, dye["access"].stringValue) {
                case ("unavailable", _): lockHint = "\(name) access could not be verified. Reload the palette to try again."
                case (_, "earned"): lockHint = "\(name) is earned through Community rewards."
                case (_, "membership"): lockHint = "\(name) requires membership or a permanent reward grant."
                default: lockHint = "\(name) is unavailable to this empire."
                }
            }
        } label: {
            ZStack {
                let plate = ShipyardPlate(cut: 5)
                plate.fill(Self.color(dye["color"].stringValue).gradient)
                plate.stroke(chosen ? OrbitPalette.ice : Color.white.opacity(0.35), lineWidth: chosen ? 2.5 : 1)
                if chosen || !unlocked {
                    Image(systemName: chosen ? "checkmark" : "lock.fill")
                        .font(.caption.weight(.bold)).foregroundStyle(.white)
                        .padding(4).background(Circle().fill(.black.opacity(0.72)))
                }
            }.padding(3).frame(minWidth: 44, maxWidth: .infinity, minHeight: 44).contentShape(Rectangle())
        }.buttonStyle(.plain)
            .accessibilityLabel("\(channel.capitalized): \(name)")
            .accessibilityValue(unlocked ? "" : "Locked")
            .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    static func color(_ hex: String?) -> Color {
        guard let hex, hex.hasPrefix("#"), hex.count == 7, let rgb = UInt32(hex.dropFirst(), radix: 16) else { return OrbitPalette.muted }
        return Color(red: Double((rgb >> 16) & 255) / 255, green: Double((rgb >> 8) & 255) / 255, blue: Double(rgb & 255) / 255)
    }
}

extension JSONValue {
    fileprivate var shipPaintID: String { self["id"].stringValue ?? "" }
}
