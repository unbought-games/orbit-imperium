import SwiftUI

enum ShipyardHullGroup: String, CaseIterable, Identifiable {
    case civil = "Civil"
    case military = "Military"

    var id: Self { self }

    static func forShip(_ itemID: String) -> Self {
        switch itemID {
        case "SmallCargo", "LargeCargo", "EspionageProbe", "Recycler", "ColonyShip", "SolarSatellite": .civil
        default: .military
        }
    }

    // Keep roles adjacent on the deck. Universes can also supply additional hulls.
    private static let displayOrder = [
        "SmallCargo", "LargeCargo", "EspionageProbe", "Recycler", "ColonyShip", "SolarSatellite",
        "LightFighter", "HeavyFighter", "Cruiser", "Battleship", "Battlecruiser",
        "Bomber", "Destroyer", "Dreadnought", "Deathstar"
    ]

    static func ordered(_ items: [DevelopmentItem]) -> [DevelopmentItem] {
        items.sorted {
            let a = displayOrder.firstIndex(of: $0.id) ?? Int.max
            let b = displayOrder.firstIndex(of: $1.id) ?? Int.max
            return (a, $0.id) < (b, $1.id)
        }
    }
}

struct ShipyardScreen: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var typeSize
    var backTitle = "Develop"
    @State private var group = ShipyardHullGroup.civil
    @State private var selectedID: String?

    var body: some View {
        let snapshot = DevelopmentSnapshot(view: game.overview, body: game.selectedBody)
        let all = ShipyardHullGroup.ordered(snapshot.catalog(.shipyard))
        let groups = ShipyardHullGroup.allCases.filter { family in all.contains { ShipyardHullGroup.forShip($0.id) == family } }
        let visibleGroup = groups.contains(group) ? group : groups.first
        let items = all.filter { ShipyardHullGroup.forShip($0.id) == visibleGroup }
        GeometryReader { proxy in
            let wide = proxy.size.width >= 800 && !typeSize.isAccessibilitySize
            let catalogWidth = wide ? min(365, proxy.size.width * 0.33) : proxy.size.width
            let chosen = items.first(where: { $0.id == selectedID })
            let preferred = preferredHull(items, snapshot: snapshot)
            let inspected = chosen ?? (wide ? preferred : nil)
            let showCatalog = wide || inspected == nil
            HStack(spacing: 0) {
                // Keep the list mounted so Back restores its group and scroll position.
                ShipyardCatalogPane(group: $group, groups: groups, visibleGroup: visibleGroup,
                                    items: items, snapshot: snapshot, selectedID: inspected?.id,
                                    rail: wide, backTitle: backTitle, back: { dismiss() }) { selectedID = $0 }
                    .frame(width: catalogWidth)
                    .frame(width: showCatalog ? catalogWidth : 0, alignment: .leading).clipped()
                    .accessibilityHidden(!showCatalog).allowsHitTesting(showCatalog)
                if wide { Rectangle().fill(OrbitPalette.gold.opacity(0.28)).frame(width: 1) }
                if let inspected {
                    ShipyardDetailScreen(itemID: inspected.id, embedded: wide, backToCatalog: { selectedID = nil })
                        .id(game.selectedBodyID + "/" + inspected.id)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            // Persist the initial wide selection so resizing into a narrow window retains the order draft.
            .onChange(of: inspected?.id, initial: true) { _, id in
                if wide { selectedID = id }
            }
        }
        .background(OrbitPalette.background)
        .shipyardChrome()
    }
    private func preferredHull(_ items: [DevelopmentItem], snapshot: DevelopmentSnapshot) -> DevelopmentItem? {
        for item in items where item.entry["enabled"].boolValue == true && item.supports(snapshot.body) {
            let requirements = item.entry["requirements"].arrayValue.compactMap(snapshot.requirement)
            if requirements.allSatisfy({ $0.current >= $0.required }) { return item }
        }
        return items.first
    }

}

private struct ShipyardCatalogPane: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var tileWidth = 152.0
    @Binding var group: ShipyardHullGroup
    let groups: [ShipyardHullGroup]
    let visibleGroup: ShipyardHullGroup?
    let items: [DevelopmentItem]
    let snapshot: DevelopmentSnapshot
    var selectedID: String?
    var rail = false
    let backTitle: String
    let back: () -> Void
    let select: (String) -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .center) {
                        title
                        Spacer(minLength: 10)
                        ShipyardBackButton(title: backTitle, action: back)
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        ShipyardBackButton(title: backTitle, action: back)
                        title
                    }
                }
                if game.selectedBody == .null {
                    Text("Loading the shipyard…").foregroundStyle(OrbitPalette.muted)
                } else {
                    let queueLayout = typeSize.isAccessibilitySize
                        ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0))
                        : AnyLayout(HStackLayout(alignment: .center, spacing: 9))
                    queueLayout {
                        ShipyardQueueStrip()
                        NavigationLink { DefenseScreen() } label: {
                            HStack(spacing: 4) {
                                Text("Defenses").font(.subheadline.weight(.medium))
                                Image(systemName: "arrow.right").font(.caption)
                            }.foregroundStyle(OrbitPalette.ice).frame(minHeight: 44)
                                .fixedSize(horizontal: true, vertical: false)
                                .contentShape(Rectangle())
                        }.buttonStyle(.plain)
                        .accessibilityLabel("Open defenses")
                        .accessibilityIdentifier("shipyard-open-defenses")
                    }
                    if items.isEmpty {
                        Text("No ship catalog is available at this colony.")
                            .font(.body).foregroundStyle(OrbitPalette.muted)
                    } else {
                        if groups.count > 1 {
                            selectors(groups, selected: visibleGroup)
                        }
                        if game.selectedBody["kind"] == "Moon" && !snapshot.catalog(.shipyard).contains(where: { $0.supports(game.selectedBody) && $0.entry["enabled"] == true }) {
                            Text("Manufacturing is unavailable on this moon. You can still inspect each hull.")
                                .font(.subheadline).foregroundStyle(OrbitPalette.muted)
                        }
                        let columns = [GridItem(.adaptive(minimum: CGFloat(tileWidth)), spacing: 8, alignment: .top)]
                        if rail || typeSize.isAccessibilitySize {
                            LazyVStack(spacing: 6) {
                                ForEach(items) { cell($0, snapshot: snapshot) }
                            }
                        } else {
                            LazyVGrid(columns: columns, alignment: .leading, spacing: 8) {
                                ForEach(items) { cell($0, snapshot: snapshot) }
                            }
                        }
                    }
                }
                if !rail { EmpirePressTipLink(source: "Shipyard").modifier(EmpirePressSource()) }
            }
            .padding(.horizontal, rail ? 12 : 16).padding(.vertical, 12)
            .frame(maxWidth: rail ? .infinity : 1040, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .background(LinearGradient(colors: [Color(red: 0.035, green: 0.095, blue: 0.108), OrbitPalette.background],
                                   startPoint: .topLeading, endPoint: .bottomTrailing))
        .refreshable { await game.refresh() }
        .accessibilityIdentifier(rail ? "shipyard-rail" : "shipyard-catalog")
    }

    private var title: some View {
        Text("Shipyard")
            .font(.system(typeSize.isAccessibilitySize ? .title2 : .largeTitle, design: .serif, weight: .medium))
            .foregroundStyle(Color(red: 0.97, green: 0.94, blue: 0.88))
            .accessibilityAddTraits(.isHeader)
    }

    private func selectors(_ groups: [ShipyardHullGroup], selected: ShipyardHullGroup?) -> some View {
        HStack(spacing: 0) {
            ForEach(groups) { family in
                let active = family == selected
                Button { group = family } label: {
                    Text(family.rawValue)
                        .font(.subheadline.weight(.semibold))
                        .frame(maxWidth: .infinity, minHeight: 44)
                        .foregroundStyle(active ? OrbitPalette.ice : OrbitPalette.muted)
                        .background(active ? OrbitPalette.ice.opacity(0.085) : .clear)
                        .overlay(alignment: .bottom) {
                            Rectangle().fill(active ? OrbitPalette.ice : OrbitPalette.muted.opacity(0.25))
                                .frame(height: active ? 2 : 1)
                        }
                        .contentShape(Rectangle())
                }.buttonStyle(.plain)
                .accessibilityLabel("\(family.rawValue) ships")
                .accessibilityAddTraits(active ? [.isSelected] : [])
                .accessibilityIdentifier("shipyard-family-\(family.rawValue)")
            }
        }
    }

    private func cell(_ item: DevelopmentItem, snapshot: DevelopmentSnapshot) -> some View {
        ShipyardHullCell(item: item, snapshot: snapshot, selected: selectedID == item.id, rail: rail || typeSize.isAccessibilitySize) {
            select(item.id)
        }
    }
}
