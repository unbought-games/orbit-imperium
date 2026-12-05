import SwiftUI

struct EmpireScreen: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var display: JSONValue?
    @State private var dashboardWidth: CGFloat = 0
    @ScaledMetric(relativeTo: .body) private var twoColumnMinimum: CGFloat = 640

    var body: some View {
        DevelopPage(title: "Empire") {
            if game.selectedBody != .null {
                VStack(alignment: .leading, spacing: 4) {
                    let layout = typeSize.isAccessibilitySize
                        ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0))
                        : AnyLayout(HStackLayout(spacing: 8))
                    layout {
                        Text(wealthTitle)
                            .font(.title3.weight(.semibold))
                            .accessibilityAddTraits(.isHeader)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        EmpireIdentityActions { display = $0 }
                    }
                    EmpireWealthLedger()
                }
                EmpireBriefingSummary()
                EmpirePressLead()
                EmpireFleetBoard()
                let summaryLayout = dashboardWidth >= twoColumnMinimum && !typeSize.isAccessibilitySize
                    ? AnyLayout(HStackLayout(alignment: .top, spacing: 16))
                    : AnyLayout(VStackLayout(alignment: .leading, spacing: 18))
                summaryLayout {
                    EmpireDirective().frame(maxWidth: .infinity, alignment: .topLeading)
                    if hasAlliance { allianceLink.frame(maxWidth: .infinity, alignment: .topLeading) }
                }
                .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { dashboardWidth = $0 }
                EmpireHoldings()
                EmpireOrbitalNetwork()
                EmpirePressTipLink()
            } else {
                ProgressView("Loading empire…")
            }
        }
        .modifier(EmpireBriefingSource())
        .modifier(EmpirePressSource())
        .toolbar(.hidden, for: .navigationBar)
    }

    private var wealthTitle: String {
        let name = display?["identity"]["name"].stringValue?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return name.isEmpty || name == "Empire" ? "Empire wealth" : "Wealth of \(name)"
    }

    private var hasAlliance: Bool { game.overview["protocol"].intValue == 4 }

    private var allianceLink: some View {
        let alliance = display?["alliance"] ?? .null
        let member = alliance["id"].stringValue != nil
        let name = alliance["name"].stringValue ?? ""
        let tag = alliance["tag"].stringValue ?? ""
        return DevelopSection(title: "Alliance") {
            NavigationLink {
                AllianceScreen(openDirectory: display != nil && !member)
            } label: {
                HStack(spacing: 12) {
                    if member && alliance["visual_identity"] != .null {
                        AllianceCrest(summary: alliance, size: 40)
                    } else {
                        Image(systemName: "person.3").font(.title2).foregroundStyle(OrbitPalette.gold)
                    }
                    VStack(alignment: .leading, spacing: 4) {
                        Text(member ? "[\(tag)] \(name)" : display == nil ? "Open alliance" : "Find your alliance")
                            .font(.headline)
                        Text(member ? "Your alliance" : "Join forces with fellow commanders.").font(.subheadline)
                            .foregroundStyle(OrbitPalette.muted)
                    }
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(OrbitPalette.ice)
                }
                .frame(minHeight: 44).developPanel().contentShape(Rectangle())
            }.buttonStyle(.plain)
        }
    }
}

private struct EmpireDirective: View {
    @EnvironmentObject private var game: GameStore
    @State private var route: ResearchRoute?

    private struct ResearchRoute: Hashable {
        let item: String?
    }

    var body: some View {
        let operation = game.overview["progression"]["research_operation"]
        let available = EmpireTraffic.enabled("Research", in: game.overview)
        DevelopSection(title: "Research directive") {
            Button {
                if let host = operation["host"].stringValue { game.selectBody(host) }
                route = ResearchRoute(item: operation["research"].stringValue)
            } label: {
                HStack(spacing: 12) {
                    if let item = operation["research"].stringValue {
                        DevelopmentArt(id: item)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(DevelopFormat.label(item)).font(.headline)
                            if let level = operation["target_level"].intValue {
                                Text("Level \(level)").font(.subheadline).foregroundStyle(OrbitPalette.muted)
                            }
                            if let host = game.bodies.first(where: { $0["id"] == operation["host"] }) {
                                Text("\(ColonyLabel.name(host)) \(ColonyLabel.coordinates(host))")
                                    .font(.caption).foregroundStyle(OrbitPalette.muted)
                            }
                            timing(operation)
                        }
                    } else {
                        Image(systemName: "flask").font(.title2).foregroundStyle(OrbitPalette.gold)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(available ? "Open research" : "Unavailable in this universe").font(.headline)
                            Text("No research in progress.").font(.subheadline).foregroundStyle(OrbitPalette.muted)
                        }
                    }
                    Spacer(minLength: 0)
                    if available {
                        Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(OrbitPalette.ice)
                    }
                }.frame(minHeight: 44).developPanel().contentShape(Rectangle())
            }
            .buttonStyle(.plain).disabled(!available)
        }
        .navigationDestination(item: $route) { destination in
            if let item = destination.item { DevelopmentOrder(area: .research, itemID: item) }
            else { ResearchScreen() }
        }
    }

    @ViewBuilder private func timing(_ operation: JSONValue) -> some View {
        if let due = operation["due_at"].intValue {
            TimelineView(.periodic(from: .now, by: 1)) { _ in
                let now = Int(game.serverNow.timeIntervalSince1970 * 1000)
                if let start = operation["started_at"].intValue, due > start {
                    ProgressView(value: Double(min(due, max(start, now)) - start), total: Double(due - start))
                        .tint(OrbitPalette.gold)
                }
                Text(due > now ? "\(DevelopFormat.duration(due - now)) remaining" : "Awaiting completion")
                    .font(.caption.monospacedDigit()).foregroundStyle(OrbitPalette.muted)
            }
        }
    }
}
