import SwiftUI

private enum WorldDestination: Hashable {
    case catalog(DevelopmentArea)
    case item(DevelopmentArea, String)
}

struct EmpireHoldings: View {
    @EnvironmentObject private var game: GameStore
    @ScaledMetric(relativeTo: .body) private var cardWidth = 340.0
    @State private var destination: WorldDestination?

    var body: some View {
        let worlds = ColonyOption.ordered(game.bodies)
        let planets = worlds.filter { $0.body["kind"] == "Planet" }.count
        let moons = worlds.count - planets
        VStack(alignment: .leading, spacing: 10) {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline) {
                    title
                    Spacer(minLength: 10)
                    tally(planets, moons)
                }
                VStack(alignment: .leading, spacing: 4) { title; tally(planets, moons) }
            }
            LazyVGrid(columns: [GridItem(.adaptive(minimum: cardWidth), spacing: 12, alignment: .top)], spacing: 12) {
                ForEach(worlds) { world in
                    WorldDossier(colony: world.body) { area, item in
                        game.selectBody(world.id)
                        destination = item.map { .item(area, $0) } ?? .catalog(area)
                    }
                }
            }
        }
        .navigationDestination(item: $destination) { route in
            switch route {
            case let .catalog(area): DevelopmentCatalog(area: area, backTitle: "Empire")
            case let .item(area, item):
                DevelopmentOrder(area: area, itemID: item, shipyardBackTitle: "Empire")
                    .id(game.selectedBodyID + item)
            }
        }
    }

    private var title: some View {
        Text("Your dominion").font(.title3.weight(.semibold)).accessibilityAddTraits(.isHeader)
    }

    private func tally(_ planets: Int, _ moons: Int) -> some View {
        Text(verbatim: "\(planets) planet\(planets == 1 ? "" : "s") · \(moons) moon\(moons == 1 ? "" : "s")")
            .font(.subheadline).foregroundStyle(OrbitPalette.muted)
            .fixedSize(horizontal: true, vertical: false)
    }
}

private enum WorldSheet: String, Identifiable {
    case rename, abandonment, climate
    var id: Self { self }
}

private struct WorldDossier: View {
    @EnvironmentObject private var game: GameStore
    let colony: JSONValue
    let open: (DevelopmentArea, String?) -> Void
    @State private var sheet: WorldSheet?

    private var id: String { colony["id"].stringValue ?? "" }
    private var name: String { ColonyLabel.name(colony) }
    private var moon: Bool { colony["kind"] == "Moon" }
    private var focused: Bool { game.selectedBodyID == id }
    private var kind: String { moon ? "Moon" : colony["id"] == game.overview["homeworld_id"] ? "Homeworld" : "Planet" }
    private var snapshot: DevelopmentSnapshot { .init(view: game.overview, body: colony) }
    private var temperature: String {
        let maximum = colony["max_temperature"].intValue ?? colony["colony"]["max_temperature"].intValue
        let minimum = colony["min_temperature"].intValue ?? colony["colony"]["min_temperature"].intValue
        guard let maximum else { return "Temperature unavailable" }
        return minimum.map { "\($0) to \(maximum) °C" } ?? "\(maximum) °C maximum"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .center, spacing: 10) {
                art
                VStack(alignment: .leading, spacing: 3) {
                    Text(verbatim: focused ? "\(kind) · Command focus" : kind)
                        .font(.caption.weight(.medium)).foregroundStyle(focused ? OrbitPalette.gold : OrbitPalette.muted)
                    Text(verbatim: name).font(.system(.title3, design: .serif, weight: .semibold))
                        .accessibilityAddTraits(.isHeader)
                }
                Spacer(minLength: 2)
                Menu {
                    Button("Manage \(moon ? "moon" : "planet")", systemImage: "hammer") { open(moon ? .facilities : .resources, nil) }
                    Button("Rename \(moon ? "moon" : "planet")", systemImage: "pencil") { sheet = .rename }
                    if !moon {
                        Button("Abandon planet", systemImage: "trash", role: .destructive) { sheet = .abandonment }
                    }
                } label: { Image(systemName: "ellipsis.circle").frame(width: 44, height: 44) }
                .accessibilityLabel("Actions for \(name)")
            }
            facts
            if moon && !game.overview["catalog"].arrayValue.contains(where: {
                $0["key"]["id"] == "LunarBase" && $0["enabled"] == true && $0["body_kinds"].arrayValue.contains("Moon")
            }) {
                Text("Fleet operations are available. Lunar Base construction is unavailable in this universe.")
                    .font(.footnote).foregroundStyle(OrbitPalette.muted)
            }
            Divider()
            WorldBalances(colony: colony)
            HStack {
                let energy = ColonyResourceReading(.energy, body: colony, production: snapshot.production)
                ResourceAmount(resource: "energy", amount: ColonyResourceReading.whole(energy.amount))
                    .foregroundStyle(energy.shortfall ? .red : .primary)
                Spacer()
                Text(game.overview["progression"]["research_operation"]["host"] == colony["id"] ? "Research host" : moon ? "Lunar outpost" : "Planetary operations")
                    .foregroundStyle(OrbitPalette.muted)
            }.font(.footnote)
            Divider()
            WorldOrders(colony: colony, open: open)
            Divider()
            VStack(spacing: 0) {
                EmpireBodyTraffic(bodyID: id)
                Divider()
                WorldInventory(colony: colony, ships: true)
                Divider()
                WorldInventory(colony: colony, ships: false)
            }
        }
        .developPanel()
        .overlay {
            RoundedRectangle(cornerRadius: 12)
                .strokeBorder(focused ? OrbitPalette.gold.opacity(0.46) : OrbitPalette.muted.opacity(0.14))
                .allowsHitTesting(false)
        }
        .sheet(item: $sheet) { choice in
            switch choice {
            case .rename: WorldRenameSheet(colony: colony)
            case .abandonment: WorldAbandonmentSheet(colony: colony)
            case .climate:
                NavigationStack {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 14) {
                            Text(verbatim: temperature).font(.title3.weight(.semibold))
                            Text("Maximum temperature affects deuterium production and solar satellite energy output.")
                            if let unit = snapshot.production["solar_satellite"]["unit_energy"].stringValue {
                                ResourceAmount(resource: "energy", amount: DevelopFormat.amount(unit) + " per satellite at 100% production")
                            }
                            if temperature == "Temperature unavailable" {
                                Text("This server has not supplied temperature data for this planet.")
                            }
                        }.frame(maxWidth: .infinity, alignment: .leading).padding()
                    }
                    .navigationTitle("Planet climate").navigationBarTitleDisplayMode(.inline)
                    .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { sheet = nil } } }
                }.presentationDetents([.medium, .large])
            }
        }
    }

    private var art: some View {
        let position = game.overview["body_appearances"][id].intValue ?? colony["coordinates"]["position"].intValue ?? 4
        let art = moon ? BodyThumbnail.moon(id) : BodyThumbnail.planet(position)
        return AsyncImage(url: game.baseURL.appendingPathComponent("art/atlas/\(art)-96.webp")) { phase in
            if let image = phase.image { image.resizable().scaledToFit() }
            else { Image(systemName: moon ? "moon.fill" : "globe").foregroundStyle(OrbitPalette.gold) }
        }.frame(width: 46, height: 46).accessibilityHidden(true)
    }

    private var facts: some View {
        VStack(alignment: .leading, spacing: 2) {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 12) { coordinates; physical }
                VStack(alignment: .leading, spacing: 2) { coordinates; physical }
            }
            if let used = colony["fields_used"].intValue, let total = colony["fields"].intValue {
                Text("\(used)/\(total) fields · \(colony["fields_reserved"].intValue ?? 0) reserved")
            }
            if moon, let created = colony["moon"]["created_at"].intValue {
                Text("Created \(Date(timeIntervalSince1970: Double(created) / 1_000).formatted(date: .abbreviated, time: .omitted))")
            }
        }.font(.footnote).foregroundStyle(OrbitPalette.muted)
    }

    private var physical: some View {
        HStack(spacing: 8) {
            if let diameter = colony["diameter_km"].intValue ?? colony["colony"]["diameter_km"].intValue {
                Text("\(diameter.formatted()) km").accessibilityLabel("Diameter \(diameter) kilometers")
            }
            if !moon {
                Button { sheet = .climate } label: {
                    HStack(spacing: 4) { Text(verbatim: temperature); Image(systemName: "info.circle") }
                        .frame(minHeight: 44)
                }.buttonStyle(.plain).foregroundStyle(OrbitPalette.ice)
            }
        }
    }

    @ViewBuilder private var coordinates: some View {
        let text = Text(verbatim: "[\(ColonyLabel.coordinates(colony))]").monospacedDigit()
        if EmpireTraffic.enabled("Galaxy", in: game.overview) {
            NavigationLink {
                GalaxyScreen(coordinates: colony["coordinates"], kind: moon ? .moon : .planet)
            } label: {
                text.frame(minHeight: 44).contentShape(Rectangle())
            }.foregroundStyle(OrbitPalette.ice).accessibilityLabel("View \(name) in Galaxy at \(ColonyLabel.coordinates(colony))")
        } else { text }
    }
}
