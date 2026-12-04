import SwiftUI

struct DevelopPage<Content: View>: View {
    @EnvironmentObject private var game: GameStore
    let title: String
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) { content }
                .frame(maxWidth: 960, alignment: .leading)
                .padding(.horizontal, 16).padding(.vertical, 12)
                .frame(maxWidth: .infinity)
        }
        .background(OrbitPalette.background)
        .gamePageHeader().navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await game.refresh() }
    }
}

struct DevelopSection<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.title3.weight(.semibold)).accessibilityAddTraits(.isHeader)
            content
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

extension View {
    func developPanel() -> some View {
        padding(14).frame(maxWidth: .infinity, alignment: .leading)
            .background(OrbitPalette.panel, in: RoundedRectangle(cornerRadius: 12))
    }
}

struct DevelopmentArt: View {
    @EnvironmentObject private var game: GameStore
    let id: String
    var large = false
    private var asset: String { DevelopFormat.label(id).lowercased().replacingOccurrences(of: " ", with: "-") }

    var body: some View {
        AsyncImage(url: game.baseURL.appendingPathComponent("art/atlas/objects/\(asset)-\(large ? 320 : 96).webp")) { phase in
            if let image = phase.image { image.resizable().scaledToFit() }
            else { Image(systemName: "circle.hexagongrid").foregroundStyle(OrbitPalette.muted) }
        }
        .frame(width: large ? 92 : 48, height: large ? 92 : 48)
        .accessibilityHidden(true)
    }
}

struct DevelopmentLink: View {
    let name: String
    let image: String
    var subtitle: String?
    var locked = false
    var body: some View {
        HStack(spacing: 12) {
            DevelopmentArt(id: image)
            VStack(alignment: .leading, spacing: 4) {
                Text(name).font(.body.weight(.semibold)).foregroundStyle(.primary)
                if let subtitle {
                    HStack(spacing: 4) {
                        if locked { Image(systemName: "lock.fill").imageScale(.small) }
                        Text(subtitle)
                    }
                    .font(.subheadline).foregroundStyle(OrbitPalette.muted)
                }
            }
            Spacer(minLength: 0)
            Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(OrbitPalette.ice)
        }
        .frame(maxHeight: .infinity, alignment: .leading)
        .developPanel().contentShape(Rectangle())
    }
}

struct ResourcesScreen: View { var body: some View { DevelopmentCatalog(area: .resources) } }
struct FacilitiesScreen: View { var body: some View { DevelopmentCatalog(area: .facilities) } }
struct ResearchScreen: View { var body: some View { DevelopmentCatalog(area: .research) } }
struct ShipyardScreen: View { var body: some View { DevelopmentCatalog(area: .shipyard) } }
struct DefenseScreen: View { var body: some View { DevelopmentCatalog(area: .defense) } }

struct DevelopRootView: View {
    var body: some View {
        DevelopPage(title: "Develop") {
            DevelopmentAreaLinks()
            DevelopmentQueue(scope: nil)
        }
    }
}

private struct DevelopmentAreaLinks: View {
    var body: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 260), spacing: 12)], spacing: 12) {
            ForEach(DevelopmentArea.allCases) { area in
                NavigationLink { DevelopmentCatalog(area: area) } label: {
                    DevelopmentLink(name: area.rawValue, image: area.representative)
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("develop-area-\(area.rawValue)")
            }
        }
    }
}

struct EmpireScreen: View {
    @EnvironmentObject private var game: GameStore
    private var snapshot: DevelopmentSnapshot { .init(view: game.overview, body: game.selectedBody) }

    var body: some View {
        DevelopPage(title: "Empire") {
            if snapshot.body != .null {
                colony
                NavigationLink { ResourcesScreen() } label: {
                    HStack {
                        Label("Develop resources", systemImage: "hammer.fill")
                        Spacer()
                        Image(systemName: "arrow.right")
                    }.font(.headline).padding(16)
                    .foregroundStyle(OrbitPalette.background)
                    .background(OrbitPalette.gold, in: RoundedRectangle(cornerRadius: 12))
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("empire-resources")
                ProductionSummary(snapshot: snapshot)
                DevelopmentQueue(scope: nil, showIdle: true)
            } else { ProgressView("Loading empire…") }
        }
    }

    private var colony: some View {
        VStack(alignment: .leading, spacing: 6) {
            Spacer(minLength: 64)
            let planet = snapshot.body
            Text(ColonyLabel.name(planet))
                .font(.system(.largeTitle, design: .serif).weight(.semibold))
                .accessibilityAddTraits(.isHeader)
            let location = ColonyLabel.coordinates(planet)
            let home = game.overview["homeworld_id"] == planet["id"]
            Text([home ? "Homeworld" : planet["kind"].stringValue, location].compactMap { $0 }.joined(separator: " · "))
                .font(.subheadline).monospacedDigit()
        }
        .padding(18).frame(maxWidth: .infinity, alignment: .leading)
        .background {
            GeometryReader { geometry in
                AsyncImage(url: game.baseURL.appendingPathComponent("art/planet-overview.jpg")) { image in
                    image.resizable().scaledToFill()
                } placeholder: { OrbitPalette.panel }
                .frame(width: geometry.size.width, height: geometry.size.height)
            }
            .overlay(LinearGradient(colors: [.clear, .black.opacity(0.85)], startPoint: .top, endPoint: .bottom))
        }
        .foregroundStyle(.white)
        .clipShape(RoundedRectangle(cornerRadius: 14))
    }
}

struct DevelopmentCatalog: View {
    @EnvironmentObject private var game: GameStore
    let area: DevelopmentArea
    private var snapshot: DevelopmentSnapshot { .init(view: game.overview, body: game.selectedBody) }

    var body: some View {
        DevelopPage(title: area.rawValue) {
            if game.selectedBody != .null {
                DevelopmentQueue(scope: area)
                if area == .resources, game.selectedBody["kind"] != "Moon", snapshot.production != .null {
                    NavigationLink { ProductionSettingsScreen().id(game.selectedBodyID) } label: {
                        HStack {
                            Label("Production settings", systemImage: "slider.horizontal.3")
                            Spacer()
                            Image(systemName: "chevron.right").font(.caption.weight(.semibold))
                        }
                        .frame(minHeight: 44).foregroundStyle(OrbitPalette.ice)
                    }.accessibilityIdentifier("develop-production-settings")
                }
                let entries = snapshot.catalog(area)
                if entries.isEmpty {
                    Text("No \(area == .resources || area == .facilities ? "buildings" : "items") available for this \(game.selectedBody["kind"].stringValue?.lowercased() ?? "body").")
                        .foregroundStyle(OrbitPalette.muted)
                } else {
                    DevelopSection(title: area.catalogTitle) {
                        if (area == .resources || area == .facilities),
                           let used = game.selectedBody["fields_used"].intValue,
                           let maximum = game.selectedBody["fields"].intValue {
                            let reserved = game.selectedBody["fields_reserved"].intValue ?? 0
                            Text("\(used) of \(maximum) fields used" + (reserved == 0 ? "" : " · \(reserved) reserved"))
                                .font(.subheadline).foregroundStyle(OrbitPalette.muted)
                        }
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: 275), spacing: 12)], alignment: .leading, spacing: 10) {
                            ForEach(entries) { item in
                                let unavailable = !item.supports(game.selectedBody) || item.entry["enabled"] != true
                                let locked = item.entry["requirements"].arrayValue.compactMap(snapshot.requirement)
                                    .contains { $0.current < $0.required }
                                NavigationLink {
                                    DevelopmentOrder(area: area, itemID: item.id)
                                        .id(game.selectedBodyID + "/" + item.id)
                                } label: {
                                    DevelopmentLink(name: item.name, image: item.id,
                                                    subtitle: unavailable ? "Unavailable here" : item.status(in: snapshot),
                                                    locked: unavailable || locked)
                                }.buttonStyle(.plain)
                                .accessibilityIdentifier("develop-item-\(item.id)")
                            }
                        }
                    }
                }
            } else { ProgressView("Loading \(area.rawValue.lowercased())…") }
        }
    }
}
