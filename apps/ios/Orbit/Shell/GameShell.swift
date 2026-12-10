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
    @Environment(\.horizontalSizeClass) private var windowSizeClass
    @Environment(\.dynamicTypeSize) private var dynamicType
    @Environment(\.fitsOrbitMenuTab) private var fitsSystemMenuTab
    private let usesBottomBar = UIDevice.current.userInterfaceIdiom == .pad
    private var fitsMenuTab: Bool { usesBottomBar || fitsSystemMenuTab }
    @State private var selection = GameDestination.empire
    @State private var compactDestinations: [GameDestination: GameDestination] = [:]
    // Only the secondary root is value-routed. Features push their details using native view links.
    @State private var menuPath: [GameDestination] = []
    @State private var headerDestination: ColonyResource?
    @StateObject private var appearances = ShipAppearanceStore()
    @Environment(\.scenePhase) private var phase
    @State private var visibleYardScreens: Set<UUID> = []
    @State private var visiblePaintScreens: Set<UUID> = []
    private var atShipyard: Bool { !visibleYardScreens.isEmpty }

    var body: some View {
        VStack(spacing: 0) {
            if usesBottomBar && visiblePaintScreens.isEmpty {
                ColonyHeader(shipyard: atShipyard, openDevelopment: openDevelopment) { EmptyView() }
            }
            tabs
                // The hidden system bar must keep all six stacks even in a narrow iPad window.
                .transformEnvironment(\.horizontalSizeClass) { if usesBottomBar { $0 = .regular } }
            if atShipyard {
                shipyardDock
            } else if usesBottomBar {
                GameBottomBar(selection: $selection, unread: unreadLabel)
            }
        }
        .environmentObject(appearances)
        .environment(\.shipyardVisibility, { id, visible, paint in
            if paint && visible { visiblePaintScreens.insert(id) } else { visiblePaintScreens.remove(id) }
            if visible { visibleYardScreens.insert(id) } else { visibleYardScreens.remove(id) }
        })
        .task(id: phase == .active && atShipyard ? game.player : nil) {
            if phase == .active && atShipyard { await appearances.observe(game) }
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
    }

    private var tabs: some View {
        TabView(selection: $selection) {
            ForEach(GameDestination.primary) { item in
                page {
                    NavigationStack {
                        item.screen
                            .navigationDestination(item: item == .develop ? $headerDestination : .constant(nil)) { resource in
                                if let building = resource.storageBuilding {
                                    DevelopmentOrder(area: .resources, itemID: building).id(game.selectedBodyID + building)
                                } else {
                                    ProductionSettingsScreen().id(game.selectedBodyID)
                                }
                            }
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

    private var shipyardDock: some View {
        HStack(spacing: 0) {
            ForEach(GameDestination.primary + [.menu]) { item in
                Button {
                    if item == .menu && !fitsMenuTab { compactDestinations[selection] = .menu }
                    else { selection = item }
                } label: {
                    VStack(spacing: 3) {
                        ShipyardDockMark(destination: item.rawValue)
                        if !dynamicType.isAccessibilitySize {
                            Text(item.rawValue).font(.caption2.weight(.semibold)).lineLimit(1)
                        }
                    }
                    .frame(maxWidth: .infinity, minHeight: 46)
                    .foregroundStyle(selection == item ? OrbitPalette.ice : OrbitPalette.muted)
                    .overlay(alignment: .top) {
                        if item == selection { Capsule().fill(OrbitPalette.ice).frame(width: 28, height: 2) }
                    }
                    .overlay(alignment: .topTrailing) {
                        if item == .inbox, let unreadLabel {
                            if dynamicType.isAccessibilitySize {
                                Circle().fill(OrbitPalette.gold).frame(width: 6, height: 6)
                                    .padding(.top, 5).padding(.trailing, 6).accessibilityHidden(true)
                            } else {
                                Text(unreadLabel).font(.caption2.bold()).padding(.horizontal, 4)
                                    .background(OrbitPalette.gold, in: Capsule()).foregroundStyle(OrbitPalette.background)
                            }
                        }
                    }.contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityShowsLargeContentViewer { Label(item.rawValue, systemImage: item.symbol) }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(item == .inbox ? unreadLabel.map { $0 == "!" ? "Inbox, unread items" : "Inbox, \($0) unread" } ?? "Inbox" : item.rawValue)
                .accessibilityAddTraits(selection == item ? .isSelected : [])
            }
        }
        .padding(.horizontal, 8).padding(.top, 2)
        .background(OrbitPalette.background)
        .overlay(alignment: .top) { Rectangle().fill(OrbitPalette.gold.opacity(0.35)).frame(height: 1) }
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isTabBar)
    }

    private var unreadLabel: String? {
        guard game.hasUnreadInbox else { return nil }
        return game.unreadBadge == nil ? "!" : game.unreadBadgeLabel
    }

    private var inboxBadge: Text? {
        unreadLabel.map { Text(verbatim: $0) }
    }

    private func page<Content: View>(@ViewBuilder content: () -> Content) -> some View {
        VStack(spacing: 0) {
            if !usesBottomBar && visiblePaintScreens.isEmpty {
                ColonyHeader(shipyard: atShipyard, openDevelopment: openDevelopment) {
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
        .environment(\.horizontalSizeClass, windowSizeClass)
        .toolbar(usesBottomBar || atShipyard ? .hidden : .automatic, for: .tabBar)
    }

    private func openDevelopment(_ resource: ColonyResource) {
        selection = .develop
        headerDestination = resource
    }
}

private struct GameBottomBar: View {
    @Binding var selection: GameDestination
    let unread: String?
    @Environment(\.horizontalSizeClass) private var sizeClass

    var body: some View {
        VStack(spacing: 0) {
            Divider()
            HStack(spacing: 0) {
                ForEach(GameDestination.primary + [.menu]) { item in
                    Button { selection = item } label: {
                        tabLabel(item)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 4)
                            .background {
                                if selection == item {
                                    Capsule().fill(OrbitPalette.ice.opacity(0.12))
                                }
                            }
                            .frame(maxWidth: .infinity, minHeight: 48)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .foregroundStyle(selection == item ? OrbitPalette.ice : OrbitPalette.muted)
                    .accessibilityLabel(item.rawValue)
                    .accessibilityValue(item == .inbox ? unread.map { $0 == "!" ? "Unread items" : "\($0) unread" } ?? "" : "")
                    .accessibilityAddTraits(selection == item ? .isSelected : [])
                }
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isTabBar)
        }
        .background(OrbitPalette.panel)
    }

    private func tabLabel(_ item: GameDestination) -> some View {
        let layout = sizeClass == .regular ? AnyLayout(HStackLayout(spacing: 7)) : AnyLayout(VStackLayout(spacing: 3))
        return layout {
            Image(systemName: item.symbol)
                .font(Font.body.weight(.medium))
            HStack(spacing: 3) {
                Text(item.rawValue)
                    .font(sizeClass == .regular ? Font.subheadline.weight(.semibold) : Font.caption)
                if item == .inbox, let unread {
                    Text(verbatim: unread)
                        .font(Font.caption2.bold())
                        .foregroundStyle(OrbitPalette.background)
                        .padding(.horizontal, 4)
                        .background(OrbitPalette.gold, in: Capsule())
                }
            }
        }
    }
}
