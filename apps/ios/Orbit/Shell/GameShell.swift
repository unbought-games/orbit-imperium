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
        .gamePageHeader().navigationTitle("Menu")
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
        .gamePageHeader().navigationTitle("Account")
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
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass
    @Environment(\.fitsOrbitMenuTab) private var fitsMenuTab
    @State private var selection = GameDestination.empire
    @State private var compactDestinations: [GameDestination: GameDestination] = [:]
    // Only the secondary root is value-routed. Features push their details using native view links.
    @State private var menuPath: [GameDestination] = []
    @State private var showingBodies = false

    var body: some View {
        tabs
            .environment(\.pageColonyPicker, usesPageHeader ? $showingBodies : nil)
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

    private var usesPageHeader: Bool {
        if #available(iOS 18, *) {
            return UIDevice.current.userInterfaceIdiom == .pad && horizontalSizeClass == .regular
        }
        return false
    }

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
            if !usesPageHeader {
                ColonyHeader(chooseColony: { showingBodies = true }) {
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
            }
            content()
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
