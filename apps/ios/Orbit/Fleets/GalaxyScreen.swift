import SwiftUI

private struct BrowsedSystem: Hashable {
    let galaxy: Int
    let system: Int
}

struct GalaxyScreen: View {
    @EnvironmentObject private var game: GameStore
    @State private var selection: BrowsedSystem?
    @State private var observation: JSONValue = .null
    @State private var sites: [FleetTarget] = []
    @State private var loadedSystem: BrowsedSystem?
    @State private var loading = false
    @State private var editSystem = false
    @State private var generation = UUID()
    @State private var target: FleetTarget?
    @State private var showEditor = false
    @State private var notice: FleetSubmissionResult?

    private let focusAddress: FleetAddress?
    private let focusKind: FleetTarget.Kind?
    @State private var profiles: [String: JSONValue] = [:]
    @State private var conversation: String?
    @State private var alliance: String?

    init(coordinates: JSONValue = .null, kind: FleetTarget.Kind? = nil) {
        let addressed = FleetAddress(coordinates)
        focusAddress = addressed
        focusKind = kind
        _selection = State(initialValue: addressed.map { BrowsedSystem(galaxy: $0.galaxy, system: $0.system) })
    }

    private var current: BrowsedSystem {
        selection ?? BrowsedSystem(galaxy: game.selectedBody["coordinates"]["galaxy"].intValue ?? 1,
                                   system: game.selectedBody["coordinates"]["system"].intValue ?? 1)
    }
    private var galaxies: Int { game.settings["galaxies"].intValue ?? max(1, current.galaxy) }
    private var systems: Int { game.settings["systems_per_galaxy"].intValue ?? max(1, current.system) }

    private var focusedRow: String? {
        guard let focusAddress, loadedSystem == current,
              let position = observation["positions"].arrayValue.first(where: { FleetAddress($0["coordinates"]) == focusAddress }) else { return nil }
        let targets = FleetOrders.targets(position: position, galaxy: observation, overview: game.overview, origin: game.selectedBodyID)
        // A historical moon or debris field may be gone. Keep the link anchored to its orbit.
        return (targets.first { $0.kind == focusKind } ?? targets.first)?.id
    }

    var body: some View {
        let focus = focusedRow
        ScrollViewReader { scroll in
            systemList(focus: focus).onChange(of: focus) { _, rowID in
                if let rowID { scroll.scrollTo(rowID, anchor: .center) }
            }
        }
        .navigationDestination(item: $conversation) { InboxConversationScreen(playerID: $0) }
        .navigationDestination(item: $alliance) { AllianceScreen(allianceID: $0) }
    }

    private func systemList(focus: String?) -> some View {
        List {
            if let notice {
                switch notice {
                case .dispatched:
                    Label("Fleet dispatched. Track its flight in Fleets.", systemImage: "checkmark.circle")
                        .foregroundStyle(OrbitPalette.ice).listRowBackground(OrbitPalette.panel)
                case .awaitingConfirmation:
                    Label("Check Fleets for this flight’s outcome before sending another fleet.", systemImage: "clock")
                        .foregroundStyle(OrbitPalette.ice).listRowBackground(OrbitPalette.panel)
                }
            }
            HStack {
                Button { move(-1) } label: { Image(systemName: "chevron.left").frame(minWidth: 44, minHeight: 44) }
                    .disabled(current.system <= 1).accessibilityLabel("Previous system")
                Spacer()
                Button { editSystem = true } label: {
                    VStack(spacing: 3) {
                        Text("Galaxy \(current.galaxy)").font(.caption).foregroundStyle(.secondary)
                        HStack { Text("System \(current.system)").font(.headline); Image(systemName: "chevron.down").font(.caption2) }
                    }
                }
                .accessibilityLabel("Choose galaxy and system")
                Spacer()
                Button { move(1) } label: { Image(systemName: "chevron.right").frame(minWidth: 44, minHeight: 44) }
                    .disabled(current.system >= systems).accessibilityLabel("Next system")
            }
            .buttonStyle(.borderless)
            .listRowBackground(OrbitPalette.panel)
            if loadedSystem == current {
                let personal = sites.filter { $0.address.galaxy == current.galaxy && $0.address.system == current.system }
                if !personal.isEmpty {
                    Section("Personal sites") {
                        ForEach(personal) { row($0, focus: focus) }
                    }.listRowBackground(OrbitPalette.panel)
                }
                Section("Orbital positions") {
                    ForEach(observation["positions"].arrayValue.indices, id: \.self) { index in
                        let position = observation["positions"].arrayValue[index]
                        ForEach(FleetOrders.targets(position: position, galaxy: observation, overview: game.overview, origin: game.selectedBodyID)) {
                            row($0, focus: focus)
                        }
                    }
                }.listRowBackground(OrbitPalette.panel)
            } else if loading {
                HStack { Spacer(); ProgressView("Loading system"); Spacer() }.listRowBackground(OrbitPalette.panel)
            } else {
                Button("Load system") { Task { await loadSystem(current) } }.listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList()
        .navigationTitle("Galaxy").navigationBarTitleDisplayMode(.inline)
        .refreshable { await loadSystem(current); await loadSites() }
        .task(id: "\(current.galaxy)-\(current.system)-\(game.revision)-\(game.communityRevision)") { await loadSystem(current) }
        .task(id: game.revision) { await loadSites() }
        .onChange(of: game.selectedBodyID) { _, _ in
            if focusAddress == nil { selection = nil }
            showEditor = false
            notice = nil
        }
        .sheet(isPresented: $editSystem) {
            FleetSystemPicker(current: current, galaxies: galaxies, systems: systems) {
                notice = nil
                selection = $0
            }
        }
        .navigationDestination(isPresented: $showEditor) {
            if let target {
                FleetDispatchScreen(target: target, origin: game.selectedBodyID) { result in
                    showEditor = false
                    notice = result
                }
            }
        }
    }

    @ViewBuilder private func row(_ target: FleetTarget, focus: String?) -> some View {
        let actionable = !target.missions.isEmpty
        let spacing: CGFloat = 13
        let label = HStack(spacing: spacing) {
            FleetTargetMark(target: target, base: game.baseURL,
                           appearance: observation["body_appearances"][target.identity.stringValue ?? ""].intValue)
            VStack(alignment: .leading, spacing: 4) {
                Text(target.title).foregroundStyle(target.kind == .empty ? OrbitPalette.muted : .primary)
                WarPlayerMark(window: target.warWindow)
                Text([target.subtitle, target.address.display].filter { !$0.isEmpty }.joined(separator: " · "))
                    .font(.caption).foregroundStyle(.secondary)
            }
            Spacer()
            if actionable { Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.secondary) }
        }
        .frame(minHeight: 42)
        .contentShape(Rectangle())
        HStack(spacing: 4) {
            if actionable {
                Button { self.target = target; showEditor = true; notice = nil } label: { label }
                    .buttonStyle(.plain).accessibilityIdentifier("galaxy.target.\(target.kind.rawValue).\(target.address.position)")
            } else {
                label.accessibilityElement(children: .combine)
            }
            if target.kind == .planet, let player = target.owner.stringValue, target.owner != game.binding["player"] {
                Menu {
                    Button("Message player", systemImage: "envelope") { conversation = player }
                    if let id = profiles[player]?["alliance"]["id"].stringValue,
                       let name = profiles[player]?["alliance"]["name"].stringValue {
                        Button(name, systemImage: "person.3") { alliance = id }
                    }
                } label: {
                    Image(systemName: "ellipsis.circle").frame(minWidth: 44, minHeight: 44)
                }.buttonStyle(.borderless).accessibilityLabel("Player actions for \(target.subtitle)")
            }
        }
        .id(target.id)
        .listRowBackground(target.id == focus
                           ? OrbitPalette.ice.opacity(0.14) : OrbitPalette.panel)
        .alignmentGuide(.listRowSeparatorLeading) { $0[.leading] + FleetTargetMark.diameter + spacing }
    }

    private func move(_ offset: Int) {
        notice = nil
        selection = BrowsedSystem(galaxy: current.galaxy, system: current.system + offset)
    }

    private func loadSystem(_ address: BrowsedSystem) async {
        let request = UUID()
        generation = request
        loading = true
        defer { if generation == request { loading = false } }
        do {
            let response = try await game.query("world", fields: ["type": "Galaxy", "galaxy": .int(Int64(address.galaxy)), "system": .int(Int64(address.system))])
            try Task.checkCancellation()
            guard generation == request, address == current else { return }
            let system = response["data"]
            guard system["galaxy"].intValue == address.galaxy, system["system"].intValue == address.system,
                  case .array = system["positions"] else { throw FleetIssue.system }
            observation = system
            profiles = [:]
            loadedSystem = address
            let source: JSONValue = ["type": "Galaxy", "galaxy": .int(Int64(address.galaxy)), "system": .int(Int64(address.system))]
            let reply = try? await game.read("player-profiles", fields: ["source": source], headers: GameStore.allianceHeaders)
            if generation == request, current == address {
                profiles = Dictionary(reply?["players"].arrayValue.compactMap { row in row["player"].stringValue.map { ($0, row) } } ?? [],
                                      uniquingKeysWith: { first, _ in first })
            }
        } catch {
            guard !Task.isCancelled, generation == request else { return }
            loadedSystem = nil
            game.report(error, operation: "Load galaxy system")
        }
    }

    private func loadSites() async {
        do {
            let response = try await game.query("world", fields: ["type": "Tutorial"])
            try Task.checkCancellation()
            sites = response["data"]["sites"].arrayValue.compactMap(FleetOrders.site)
        } catch {
            guard !Task.isCancelled else { return }
            sites = []
            game.report(error, operation: "Load personal mission sites")
        }
    }
}

private struct FleetSystemPicker: View {
    @Environment(\.dismiss) private var dismiss
    let galaxies: Int
    let systems: Int
    let choose: (BrowsedSystem) -> Void
    @State private var galaxy: String
    @State private var system: String

    init(current: BrowsedSystem, galaxies: Int, systems: Int, choose: @escaping (BrowsedSystem) -> Void) {
        self.galaxies = galaxies
        self.systems = systems
        self.choose = choose
        _galaxy = State(initialValue: String(current.galaxy))
        _system = State(initialValue: String(current.system))
    }

    private var selection: BrowsedSystem? {
        guard let g = Int(galaxy), let s = Int(system), (1...galaxies).contains(g), (1...systems).contains(s) else { return nil }
        return BrowsedSystem(galaxy: g, system: s)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LabeledContent("Galaxy") { TextField("Galaxy", text: $galaxy).accessibilityLabel("Galaxy").multilineTextAlignment(.trailing) }
                    LabeledContent("System") { TextField("System", text: $system).accessibilityLabel("System").multilineTextAlignment(.trailing) }
                } footer: { Text("Galaxy 1–\(galaxies) · System 1–\(systems)") }
            }
            .keyboardType(.numberPad)
            .navigationTitle("Choose system").navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Go") { if let selection { choose(selection); dismiss() } }.disabled(selection == nil)
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}

extension View {
    func fleetList() -> some View {
        self.scrollContentBackground(.hidden).background(OrbitPalette.background)
            .scrollDismissesKeyboard(.interactively)
    }
}
