import SwiftUI

private enum GameDestination: String, CaseIterable, Identifiable {
    case empire = "Empire", develop = "Develop", galaxy = "Galaxy", fleets = "Fleets"
    var id: Self { self }
    var symbol: String {
        switch self {
        case .empire: "globe"
        case .develop: "hammer"
        case .galaxy: "sparkles"
        case .fleets: "paperplane"
        }
    }

    @ViewBuilder var screen: some View {
        switch self {
        case .empire: EmpireScreen()
        case .develop: DevelopRootView()
        case .galaxy: GalaxyScreen()
        case .fleets: FleetsScreen()
        }
    }
}

struct GameShell: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.horizontalSizeClass) private var sizeClass
    @State private var destination = GameDestination.empire
    @State private var showingBodies = false
    @State private var account = false

    var body: some View {
        GeometryReader { geometry in
            let rail = geometry.size.width >= 820
            HStack(spacing: 0) {
                if rail {
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Image("OrbitMark").resizable().frame(width: 30, height: 30)
                            Text("Orbit Imperium").font(.system(.headline, design: .serif))
                        }.padding(.bottom, 22)
                        ForEach(GameDestination.allCases) { item in
                            Button { destination = item } label: {
                                Label(item.rawValue, systemImage: item.symbol)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(.horizontal, 12).frame(minHeight: 44)
                                    .background(destination == item ? OrbitPalette.panel : .clear, in: RoundedRectangle(cornerRadius: 8))
                            }
                            .accessibilityAddTraits(destination == item ? .isSelected : [])
                        }
                        Spacer()
                    }.padding(16).frame(width: 192)
                    Divider()
                }
                VStack(spacing: 0) {
                    colonyBar
                    Divider()
                    if game.pendingCommand {
                        HStack {
                            ProgressView().controlSize(.small)
                            Text("Checking your order").font(.footnote)
                            Spacer()
                            Button("Check now") { Task { await game.reconcile() } }
                                .font(.footnote).frame(minHeight: 44).disabled(game.isSubmitting)
                        }.padding(.horizontal, 16).background(OrbitPalette.panel)
                    }
                    TabView(selection: $destination) {
                        ForEach(GameDestination.allCases) { item in
                            NavigationStack { item.screen.environment(\.horizontalSizeClass, sizeClass) }
                                .toolbar(rail ? .hidden : .visible, for: .tabBar)
                                .tabItem { Label(item.rawValue, systemImage: item.symbol) }.tag(item)
                        }
                    }
                    // Use system tabs on narrow windows. The screen retains its actual size class.
                    .environment(\.horizontalSizeClass, .compact)
                }
            }
        }
        .onChange(of: destination) { _, _ in Task { await game.renewIfActive() } }
        .simultaneousGesture(TapGesture().onEnded { Task { await game.renewIfActive() } })
        .sheet(isPresented: $showingBodies) { bodiesSheet }
        .sheet(isPresented: $account) { accountSheet }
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
