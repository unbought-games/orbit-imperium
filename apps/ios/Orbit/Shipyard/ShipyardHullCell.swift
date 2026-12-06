import SwiftUI

struct ShipyardHullCell: View {
    @EnvironmentObject private var game: GameStore
    @EnvironmentObject private var appearances: ShipAppearanceStore
    @ScaledMetric(relativeTo: .body) private var artHeight = 88.0
    @Environment(\.dynamicTypeSize) private var typeSize
    let item: DevelopmentItem
    let snapshot: DevelopmentSnapshot
    let selected: Bool
    let rail: Bool
    let select: () -> Void

    private var blocked: String? {
        guard item.entry["enabled"] == true && item.supports(snapshot.body) else { return "Unavailable here" }
        let missing = item.entry["requirements"].arrayValue.compactMap(snapshot.requirement)
            .first(where: { $0.current < $0.required })
        return missing.map { "Requires \($0.name) \($0.required)" }
    }

    var body: some View {
        Button(action: select) {
            Group {
                if rail {
                    HStack(spacing: 12) {
                        hull.frame(width: typeSize.isAccessibilitySize ? 54 : 90, height: 66)
                        legend
                    }
                    .padding(.horizontal, 9).padding(.vertical, 4)
                } else {
                    VStack(alignment: .leading, spacing: 0) {
                        hull.frame(height: min(artHeight, 104))
                        legend.padding(.horizontal, 12).padding(.bottom, 11)
                    }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background {
                ShipyardPlate(cut: 7).fill(LinearGradient(
                    colors: [Color(red: 0.087, green: 0.151, blue: 0.165), Color(red: 0.039, green: 0.090, blue: 0.105)],
                    startPoint: .topLeading, endPoint: .bottomTrailing))
            }
            .overlay { ShipyardPlate(cut: 7).stroke(selected ? OrbitPalette.ice : OrbitPalette.muted.opacity(0.30), lineWidth: selected ? 1.5 : 0.75) }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(item.name)
        .accessibilityValue([item.status(in: snapshot), blocked].compactMap { $0 }.joined(separator: ". "))
        .accessibilityHint("Inspect ship and production orders")
        .accessibilityAddTraits(selected ? [.isSelected] : [])
        .accessibilityIdentifier("develop-item-\(item.id)")
    }

    private var hull: some View {
        let path = appearances.artworkPath(for: item.id, width: 400)
        let url = path.flatMap { URL(string: $0, relativeTo: game.baseURL)?.absoluteURL }
        return ShipyardHull(itemID: item.id, artworkURL: url)
            .padding(.horizontal, rail ? 1 : 3)
            .frame(maxWidth: .infinity)
            .accessibilityHidden(true)
    }

    private var legend: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(verbatim: item.name)
                .font(.system(.headline, design: .serif, weight: .semibold))
                .foregroundStyle(.white)
                .fixedSize(horizontal: false, vertical: true)
            Text(verbatim: item.status(in: snapshot))
                .font(.caption.monospacedDigit())
                .foregroundStyle(OrbitPalette.muted)
            if let blocked {
                HStack(alignment: .firstTextBaseline, spacing: 4) {
                    Image(systemName: "lock").font(.caption2)
                    Text(verbatim: blocked)
                }
                .font(.caption)
                .foregroundStyle(OrbitPalette.gold)
            }
        }.frame(maxWidth: .infinity, alignment: .leading)
    }
}
