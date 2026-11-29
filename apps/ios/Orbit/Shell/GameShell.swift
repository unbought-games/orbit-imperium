import SwiftUI

private enum GameDestination: String, CaseIterable, Identifiable {
    case empire = "Empire", develop = "Develop", galaxy = "Galaxy", fleets = "Fleets"
    case inbox = "Inbox", alliance = "Alliance", simulator = "Combat Simulator", menu = "Menu"
    var id: Self { self }
    static let sidebar: [Self] = [.empire, .develop, .galaxy, .fleets, .inbox, .alliance, .simulator]
    static let primary: [Self] = [.empire, .develop, .galaxy, .fleets]
    var symbol: String {
        switch self {
        case .empire: "globe"
        case .develop: "hammer"
        case .galaxy: "sparkles"
        case .fleets: "paperplane"
        case .inbox: "envelope"
        case .alliance: "person.3"
        case .simulator: "scope"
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
        case .menu: MoreDestinations()
        }
    }
}

private struct MoreDestinations: View {
    @EnvironmentObject private var game: GameStore
    var body: some View {
        List {
            Section("Community") {
                row(.inbox)
                row(.alliance)
            }.listRowBackground(OrbitPalette.panel)
            Section("Tools") { row(.simulator) }.listRowBackground(OrbitPalette.panel)
        }
        .scrollContentBackground(.hidden).background(OrbitPalette.background)
        .navigationTitle("Menu")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func row(_ item: GameDestination) -> some View {
        NavigationLink(value: item) {
            HStack {
                Label(item.rawValue, systemImage: item.symbol)
                Spacer()
                if item == .inbox && game.hasUnreadInbox { UnreadMark(text: game.unreadBadgeLabel) }
            }.frame(minHeight: 44)
        }.accessibilityIdentifier("menu.\(item.rawValue)")
    }
}

private struct UnreadMark: View {
    var text: String? = nil
    var body: some View {
        Group {
            if let text {
                Text(text).font(.caption.weight(.semibold)).foregroundStyle(OrbitPalette.gold)
            } else {
                Circle().fill(OrbitPalette.gold).frame(width: 8, height: 8)
            }
        }.accessibilityLabel(text.map { "\($0) unread inbox items" } ?? "Unread inbox items")
    }
}

struct GameShell: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.horizontalSizeClass) private var sizeClass
    // The Menu stack also owns secondary
    // destinations reached from the sidebar, so folding retains the current detail.
    @State private var selection = GameDestination.empire
    // Only the secondary root is value-routed. Features push their details using native view links.
    @State private var menuPath: [GameDestination] = []
    private var current: GameDestination? { selection == .menu ? menuPath.first : selection }
    @State private var showingBodies = false
    @State private var account = false

    var body: some View {
        GeometryReader { geometry in
            let rail = geometry.size.width >= 820
            HStack(spacing: 0) {
                if rail {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack {
                                Image("OrbitMark").resizable().frame(width: 30, height: 30)
                                Text("Orbit Imperium").font(.system(.headline, design: .serif))
                            }.padding(.bottom, 22)
                            ForEach(GameDestination.sidebar) { item in
                                Button { open(item) } label: {
                                    HStack {
                                        Label(item.rawValue, systemImage: item.symbol)
                                        if item == .inbox && game.hasUnreadInbox { UnreadMark() }
                                    }
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .padding(.horizontal, 12).frame(minHeight: 44)
                                        .background(current == item ? OrbitPalette.panel : .clear, in: RoundedRectangle(cornerRadius: 8))
                                }
                                .accessibilityAddTraits(current == item ? .isSelected : [])
                            }
                        }.padding(16)
                    }.scrollBounceBehavior(.basedOnSize).frame(width: 192)
                    Divider()
                }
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
                    TabView(selection: $selection) {
                        ForEach(GameDestination.primary) { item in
                            NavigationStack { item.screen.environment(\.horizontalSizeClass, sizeClass) }
                                .toolbar(rail ? .hidden : .visible, for: .tabBar)
                                .tabItem { Label(item.rawValue, systemImage: item.symbol) }.tag(item)
                        }
                        NavigationStack(path: $menuPath) {
                            MoreDestinations()
                                .navigationDestination(for: GameDestination.self) { item in
                                    item.screen
                                        .environment(\.horizontalSizeClass, sizeClass)
                                        .navigationBarBackButtonHidden(rail)
                                }
                        }
                        .toolbar(rail ? .hidden : .visible, for: .tabBar)
                        .tabItem {
                            Label("Menu", systemImage: "line.3.horizontal")
                                .accessibilityLabel(game.hasUnreadInbox ? "Menu, unread inbox items" : "Menu")
                        }
                        .badge(game.unreadBadge?.total ?? 0)
                        .tag(GameDestination.menu)
                    }
                    // Use system tabs on narrow windows. The screen retains its actual size class.
                    .environment(\.horizontalSizeClass, .compact)
                }
            }
        }
        .onChange(of: menuPath) { _, _ in Task { await game.renewIfActive() } }
        .onChange(of: selection) { _, _ in Task { await game.renewIfActive() } }
        .sheet(isPresented: $showingBodies) { bodiesSheet }
        .sheet(isPresented: $account) { accountSheet }
    }

    private func open(_ item: GameDestination) {
        if GameDestination.primary.contains(item) { selection = item }
        else {
            if menuPath.first != item { menuPath = [item] }
            selection = .menu
        }
    }

    private var colonyBar: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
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
                Spacer(minLength: 0)
                Button { account = true } label: {
                    Image(systemName: "person.crop.circle").font(.title3).frame(width: 44, height: 44)
                }.accessibilityLabel("Account")
            }
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 16) { resourceAmounts }
                ScrollView(.horizontal) { HStack(spacing: 12) { resourceAmounts } }.scrollIndicators(.hidden)
            }.font(.subheadline).padding(.bottom, 6)
        }
        .padding(.leading, 16).padding(.trailing, 8)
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

    private var accountSheet: some View {
        NavigationStack {
            List {
                LabeledContent("Universe") {
                    Text(game.universeName).foregroundStyle(OrbitPalette.muted)
                }.listRowBackground(OrbitPalette.panel)
                Button("Sign out of this device", role: .destructive) {
                    account = false
                    Task { await game.signOut() }
                }.listRowBackground(OrbitPalette.panel)
            }
            .scrollContentBackground(.hidden).background(OrbitPalette.background)
            .navigationTitle("Account").navigationBarTitleDisplayMode(.inline)
            .toolbar { Button("Done") { account = false } }
        }.presentationDetents([.medium]).presentationDragIndicator(.visible)
    }
}

private extension JSONValue {
    var selfID: String { self["id"].stringValue ?? "" }
}
