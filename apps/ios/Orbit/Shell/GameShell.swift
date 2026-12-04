import SwiftUI

private enum GameDestination: String, Identifiable {
    case empire = "Empire", develop = "Develop", galaxy = "Galaxy", fleets = "Fleets"
    case inbox = "Inbox", alliance = "Alliance", simulator = "Combat Simulator", account = "Account", menu = "Menu"
    var id: Self { self }
    static let primary: [Self] = [.empire, .develop, .galaxy, .fleets, .inbox]
    static let secondary: [Self] = [.alliance, .simulator, .account]

    var symbol: String {
        switch self {
        case .empire: "globe"
        case .develop: "hammer"
        case .galaxy: "sparkles"
        case .fleets: "paperplane"
        case .inbox: "envelope"
        case .alliance: "person.3"
        case .simulator: "scope"
        case .account: "person.crop.circle"
        case .menu: "line.3.horizontal"
        }
    }

    @ViewBuilder var screen: some View {
        switch self {
        case .empire: EmpireScreen()
        case .develop: DevelopRootView()
        case .galaxy: GalaxyScreen()
        case .fleets: FleetsScreen()
        case .inbox: InboxScreen()
        case .alliance: AllianceScreen()
        case .simulator: CombatSimulatorScreen()
        case .account: AccountScreen()
        case .menu: MoreDestinations()
        }
    }
}

private struct MoreDestinations: View {
    var body: some View {
        List {
            ForEach(GameDestination.secondary) { item in
                NavigationLink(value: item) {
                    Label(item.rawValue, systemImage: item.symbol).frame(minHeight: 44)
                }
                .accessibilityIdentifier("menu.\(item.rawValue)")
            }
            .listRowBackground(OrbitPalette.panel)
        }
        .scrollContentBackground(.hidden).background(OrbitPalette.background)
        .navigationTitle("Menu")
        .navigationBarTitleDisplayMode(.inline)
    }
}

private struct AccountScreen: View {
    @EnvironmentObject private var game: GameStore

    var body: some View {
        List {
            LabeledContent("Universe") {
                Text(game.universeName).foregroundStyle(OrbitPalette.muted)
            }.listRowBackground(OrbitPalette.panel)
            Button("Sign out of this device", role: .destructive) {
                Task { await game.signOut() }
            }
            .disabled(game.signing)
            .listRowBackground(OrbitPalette.panel)
        }
        .scrollContentBackground(.hidden).background(OrbitPalette.background)
        .navigationTitle("Account")
        .navigationBarTitleDisplayMode(.inline)
    }
}

private extension EnvironmentValues {
    // Compact horizontal tab bars reserve their fifth slot for More when given a sixth tab.
    var fitsOrbitMenuTab: Bool {
        if #available(iOS 27.1, *), toolbarVerticalEdge != nil { return true }
        return horizontalSizeClass == .regular
    }
}

struct GameShell: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.fitsOrbitMenuTab) private var fitsMenuTab
    @State private var selection = GameDestination.empire
    @State private var compactDestinations: [GameDestination: GameDestination] = [:]
    // Only the secondary root is value-routed. Features push their details using native view links.
    @State private var menuPath: [GameDestination] = []
    @State private var showingBodies = false

    var body: some View {
        VStack(spacing: 0) {
            if placesHeaderAboveTabs { colonyHeader }
            tabs
        }
        .onChange(of: compactDestinations) { _, _ in Task { await game.renewIfActive() } }
        .onChange(of: menuPath) { _, _ in Task { await game.renewIfActive() } }
        .onChange(of: selection) { _, _ in Task { await game.renewIfActive() } }
        .onChange(of: fitsMenuTab) { _, fits in
            if !fits && selection == .menu {
                compactDestinations[.empire] = menuPath.last ?? .menu
                selection = .empire
            }
        }
        .sheet(isPresented: $showingBodies) { bodiesSheet }
    }

    // iPadOS floats its tab strip at the top. Give it a separate row so it can
    // never cover a long colony name or the pending-order controls.
    private var placesHeaderAboveTabs: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    private var tabs: some View {
        TabView(selection: $selection) {
            ForEach(GameDestination.primary) { item in
                page {
                    NavigationStack {
                        item.screen
                            .navigationDestination(item: $compactDestinations[item]) { $0.screen }
                            .navigationDestination(for: GameDestination.self) { $0.screen }
                    }
                }
                .tabItem {
                    Label(item.rawValue, systemImage: item.symbol)
                        .accessibilityLabel(item == .inbox && game.hasUnreadInbox ? "Inbox, unread items" : item.rawValue)
                }
                .badge(item == .inbox ? inboxBadge : nil)
                .tag(item)
            }
            if fitsMenuTab {
                page {
                    NavigationStack(path: $menuPath) {
                        MoreDestinations()
                            .navigationDestination(for: GameDestination.self) { $0.screen }
                    }
                }
                .tabItem { Label(GameDestination.menu.rawValue, systemImage: GameDestination.menu.symbol) }
                .tag(GameDestination.menu)
            }
        }
    }

    private var inboxBadge: Text? {
        guard game.hasUnreadInbox else { return nil }
        return Text(verbatim: game.unreadBadge == nil ? "!" : game.unreadBadgeLabel)
    }

    private func page<Content: View>(@ViewBuilder content: () -> Content) -> some View {
        VStack(spacing: 0) {
            if !placesHeaderAboveTabs { colonyHeader }
            content()
        }
    }

    private var colonyHeader: some View {
        VStack(spacing: 0) {
            colonyBar
            Divider()
            if game.pendingCommand {
                HStack {
                    ProgressView().controlSize(.small)
                    Text(game.pendingStatus).font(.footnote)
                    Spacer()
                    Button("Check now") { Task { await game.reconcile() } }
                        .font(.footnote).frame(minHeight: 44).disabled(game.isSubmitting)
                }.padding(.horizontal, 16).background(OrbitPalette.panel)
            }
        }
        .background(OrbitPalette.background)
        .accessibilityElement(children: .contain)
    }

    private var colonyBar: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Button { showingBodies = true } label: {
                    HStack(spacing: 8) {
                        Image(systemName: game.selectedBody["kind"] == "Moon" ? "moon" : "globe")
                            .foregroundStyle(OrbitPalette.gold)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(ColonyLabel.name(game.selectedBody)).font(.headline).lineLimit(2)
                            Text(verbatim: ColonyLabel.coordinates(game.selectedBody))
                                .font(.caption.monospacedDigit()).foregroundStyle(OrbitPalette.muted)
                        }
                        Image(systemName: "chevron.down").font(.caption)
                    }.frame(minHeight: 44)
                }
                .buttonStyle(.plain).accessibilityLabel("Choose colony, \(ColonyLabel.name(game.selectedBody)), \(ColonyLabel.coordinates(game.selectedBody))")
                Spacer(minLength: 8)
                if !fitsMenuTab {
                    Menu {
                        ForEach(GameDestination.secondary) { item in
                            Button(item.rawValue, systemImage: item.symbol) {
                                compactDestinations[selection] = item
                            }
                        }
                    } label: {
                        Text("Menu").frame(minWidth: 44, minHeight: 44)
                    }
                }
            }
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 16) { resourceAmounts }
                ScrollView(.horizontal) { HStack(spacing: 12) { resourceAmounts } }.scrollIndicators(.hidden)
            }.font(.subheadline).padding(.bottom, 6)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 16)
    }

    @ViewBuilder private var resourceAmounts: some View {
        ForEach(["metal", "crystal", "deuterium"], id: \.self) { key in
            ResourceAmount(resource: key, amount: ColonyLabel.balance(game.selectedBody["amounts"][key]))
        }
    }

    private var bodiesSheet: some View {
        NavigationStack {
            List(game.bodies, id: \.selfID) { body in
                Button {
                    if let id = body["id"].stringValue { game.selectBody(id) }
                    showingBodies = false
                } label: {
                    HStack {
                        Image(systemName: body["kind"] == "Moon" ? "moon" : "globe").foregroundStyle(OrbitPalette.gold)
                        VStack(alignment: .leading) {
                            Text(ColonyLabel.name(body))
                            Text("\(body["kind"].stringValue ?? "") · \(ColonyLabel.coordinates(body))").font(.caption).foregroundStyle(OrbitPalette.muted)
                        }
                        Spacer()
                        if body["id"].stringValue == game.selectedBodyID { Image(systemName: "checkmark").accessibilityLabel("Selected") }
                    }.frame(minHeight: 44)
                }.listRowBackground(OrbitPalette.panel)
            }
            .scrollContentBackground(.hidden).background(OrbitPalette.background)
            .navigationTitle("Choose colony").navigationBarTitleDisplayMode(.inline)
            .toolbar { Button("Done") { showingBodies = false } }
        }.presentationDetents([.medium, .large]).presentationDragIndicator(.visible)
    }
}

private extension JSONValue {
    var selfID: String { self["id"].stringValue ?? "" }
}
