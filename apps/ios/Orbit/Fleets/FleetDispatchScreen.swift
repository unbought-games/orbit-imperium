import SwiftUI

enum FleetSubmissionResult {
    case dispatched, awaitingConfirmation
}

struct FleetDispatchScreen: View {
    @EnvironmentObject private var game: GameStore
    let target: FleetTarget
    let origin: String
    let didSend: (FleetSubmissionResult) -> Void
    @State private var reviewOnOpen: Bool
    @State private var mission: FleetMission
    @State private var manifest: FleetManifest
    @State private var warWindow: JSONValue
    @State private var terms: JSONValue?
    @State private var reviewedBinding: JSONValue = .null
    @State private var working = false
    @State private var active = false
    @FocusState private var editing: Bool

    init(target: FleetTarget, origin: String, mission: FleetMission? = nil, ships: [String: String] = [:], speed: Int = 100,
         reviewOnOpen: Bool = false, didSend: @escaping (FleetSubmissionResult) -> Void) {
        self.target = target
        _warWindow = State(initialValue: target.warWindow)
        self.origin = origin
        self.didSend = didSend
        _mission = State(initialValue: mission ?? target.missions.first ?? .transport)
        _reviewOnOpen = State(initialValue: reviewOnOpen)
        var draft = FleetManifest()
        for ship in target.recommendation { draft.ships[ship] = "1" }
        if !ships.isEmpty { draft.ships = ships }
        draft.speed = speed
        _manifest = State(initialValue: draft)
    }

    private var ships: [String: Int64] {
        FleetOrders.inventory(body: game.selectedBody, catalog: game.overview["catalog"])
    }

    private var problem: String? {
        guard origin == game.selectedBodyID else { return "The departure body changed. Choose the target again." }
        guard !ships.isEmpty else { return "Build a mobile ship at the Shipyard or choose a different departure body." }
        return manifest.problem(mission: mission, inventory: ships, balances: game.selectedBody["amounts"])
    }

    var body: some View {
        List {
            Section {
                routeRow("From", game.selectedBody["name"].stringValue ?? game.selectedBody["kind"].stringValue ?? "Departure body",
                         FleetAddress(game.selectedBody["coordinates"])?.display)
                routeRow("To", target.title, destinationDetail, war: warWindow)
                if let briefing = target.briefing { Text(briefing).font(.subheadline).foregroundStyle(.secondary) }
            }.listRowBackground(OrbitPalette.panel)
            if let terms {
                FleetReview(terms: terms, mission: mission, now: game.serverNow)
                if let rule = terms["bashing_warning"]["rule"].stringValue {
                    Section {
                        Label("Bashing risk", systemImage: "exclamationmark.triangle")
                            .font(.headline).foregroundStyle(OrbitPalette.gold)
                        Text("Your fleets could exceed six qualifying attacks on this \(target.kind == .moon ? "moon" : "planet") in 24 hours. A seventh qualifying hit triggers a ban.")
                        NavigationLink("Read the bashing rule") {
                            ScrollView {
                                Text(rule.trimmingCharacters(in: .whitespacesAndNewlines))
                                    .frame(maxWidth: 600, alignment: .leading).padding()
                            }
                            .navigationTitle("Bashing rule")
                            .navigationBarTitleDisplayMode(.inline)
                        }
                    }.listRowBackground(OrbitPalette.panel)
                }
                Section {
                    OrbitPrimaryButton(title: working ? "Sending…" : launchTitle, busy: working) {
                        Task { await launch(terms) }
                    }
                    .disabled(working || game.pendingCommand || game.isSubmitting || origin != game.selectedBodyID)
                    .accessibilityIdentifier("fleet.launch")
                    Button("Edit fleet") { self.terms = nil }.disabled(working)
                }.listRowBackground(OrbitPalette.panel)
            } else {
                editor
                Section {
                    OrbitPrimaryButton(title: working ? "Checking flight…" : "Review flight", busy: working) {
                        editing = false
                        Task { await quote() }
                    }
                    .disabled(working || problem != nil || game.pendingCommand || game.isSubmitting)
                    .accessibilityIdentifier("fleet.review")
                } footer: {
                    if let problem { Text(problem) }
                }
                .listRowBackground(OrbitPalette.panel)
            }
        }
        .id(terms == nil)
        .fleetList()
        .navigationTitle(terms == nil ? "Prepare fleet" : "Review flight")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: "\(game.revision)-\(game.communityRevision)-\(target.id)") {
            guard let owner = target.owner.stringValue, owner != game.player?.player else { return }
            let source: JSONValue = ["type":"Rankings", "players":[.string(owner)]]
            if let response = try? await game.read("player-profiles", fields: ["source":source]),
               !Task.isCancelled {
                warWindow = response["players"].arrayValue.first { $0["player"] == target.owner }?["war_with_viewer"] ?? .null
            }
        }
        .onAppear { active = true }
        .task {
            if reviewOnOpen {
                reviewOnOpen = false
                await quote()
            }
        }
        .onDisappear { active = false }
        .toolbar {
            ToolbarItemGroup(placement: .keyboard) {
                Spacer()
                Button("Done") { editing = false }
            }
        }
    }

    @ViewBuilder private var editor: some View {
        Section {
            if target.missions.count > 1 {
                Picker("Mission", selection: $mission) {
                    ForEach(target.missions) { Text($0.name).tag($0) }
                }
            } else { LabeledContent("Mission", value: mission.name) }
            Picker("Flight speed", selection: $manifest.speed) {
                ForEach(Array(stride(from: 100, through: 10, by: -10)), id: \.self) { Text("\($0)%").tag($0) }
            }
            if mission == .hold {
                Picker("Hold time", selection: $manifest.holdHours) {
                    ForEach([0, 1, 2, 4, 8, 16, 32], id: \.self) { Text("\($0) h").tag($0) }
                }
            }
        } footer: { Text(mission.explanation) }
        .listRowBackground(OrbitPalette.panel).disabled(working)
        if target.stock != .null {
            Section(target.kind == .debris ? "Debris" : "Stockpile") {
                FleetResources(amounts: target.stock, wholeUnits: target.kind == .debris)
            }.listRowBackground(OrbitPalette.panel)
        }
        Section {
            if ships.isEmpty {
                Label("No ships stationed here", systemImage: "shippingbox").foregroundStyle(.secondary)
            } else {
                ForEach(Array(Set(ships.keys).union(manifest.ships.keys)).sorted(), id: \.self) { ship in
                    HStack {
                        VStack(alignment: .leading, spacing: 3) {
                            Text(FleetOrders.name(ship))
                            Text("\(ships[ship, default: 0].formatted()) available").font(.caption).foregroundStyle(.secondary)
                        }
                        Spacer()
                        amountEntry(FleetOrders.name(ship), text: Binding(get: { manifest.ships[ship] ?? "" }, set: { manifest.ships[ship] = $0 }), id: "ship.\(ship)")
                    }
                }
            }
        } header: {
            HStack {
                Text("Ships")
                Spacer()
                if !ships.isEmpty {
                    Button("Add all") { manifest.ships = ships.mapValues { String($0) } }
                        .textCase(nil).accessibilityLabel("Add all ships")
                }
            }
        }
        .listRowBackground(OrbitPalette.panel).disabled(working)
        Section {
            ForEach(FleetOrders.resources, id: \.self) { key in
                HStack {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(key.capitalized)
                        ResourceAmount(resource: key, amount: FleetOrders.amount(game.selectedBody["amounts"][key]) + " available")
                            .font(.caption)
                    }
                    Spacer()
                    amountEntry(key.capitalized, text: Binding(get: { manifest.cargo[key] ?? "" }, set: { manifest.cargo[key] = $0 }), id: "cargo.\(key)")
                }
            }
            Toggle("Fill remaining space", isOn: $manifest.fillRemaining)
                .disabled(FleetOrders.resources.allSatisfy { !(manifest.cargo[$0] ?? "").isEmpty })
        } header: { Text("Cargo") } footer: {
            if manifest.fillRemaining { Text("At departure, empty fields share the space left after fuel. Entered amounts are exact.") }
        }
        .listRowBackground(OrbitPalette.panel).disabled(working)
    }

    private func amountEntry(_ name: String, text: Binding<String>, id: String) -> some View {
        TextField("0", text: text)
            .keyboardType(.numberPad).focused($editing).textFieldStyle(.roundedBorder)
            .multilineTextAlignment(.trailing).monospacedDigit().frame(maxWidth: 110)
            .accessibilityLabel("\(name) quantity").accessibilityIdentifier("fleet.\(id)")
    }

    private var destinationDetail: String {
        switch target.kind {
        case .planet, .moon:
            let owner = target.owner == game.binding["player"] ? "You" :
                game.overview["player_names"][target.owner.stringValue ?? ""].stringValue ?? target.subtitle
            return [target.kind.rawValue, owner, target.address.display].joined(separator: " · ")
        default: return target.address.display
        }
    }

    private var launchTitle: String {
        switch mission {
        case .destroyMoon: return "Attempt moon destruction"
        case .deploy: return "Deploy to \(target.title)"
        case .transport: return "Transport to \(target.title)"
        case .attack: return "Attack \(target.title)"
        case .espionage: return "Spy on \(target.title)"
        case .hold: return "Defend \(target.title)"
        case .colonize: return "Colonize \(target.address.display)"
        case .harvest: return "Harvest debris at \(target.address.display)"
        }
    }

    private func routeRow(_ label: String, _ name: String, _ coordinates: String?, war: JSONValue = .null) -> some View {
        LabeledContent {
            VStack(alignment: .trailing) {
                Text(name).foregroundStyle(.primary)
                WarPlayerMark(window: war)
                if let coordinates { Text(coordinates).font(.caption.monospacedDigit()).foregroundStyle(.secondary) }
            }
        } label: { Text(label) }
    }

    private func quote() async {
        guard !working, problem == nil, let owner = game.binding["player"].stringValue else { return }
        working = true
        defer { working = false }
        do {
            let destination = try await game.query("world", fields: target.resolve)["data"]
            guard active, origin == game.selectedBodyID else { return }
            guard target.matches(destination) else { throw FleetIssue.destination }
            let intent = manifest.intent(origin: origin, owner: owner, destination: destination, mission: mission)
            let quote = try await game.query("world", fields: ["type": "FleetQuote", "intent": intent])["data"]
            guard active, origin == game.selectedBodyID else { return }
            guard FleetQuote.matches(quote, intent: intent, profile: game.overview["profile_hash"]) else { throw FleetIssue.terms }
            reviewedBinding = game.binding
            terms = quote
        } catch is CancellationError {
        } catch {
            if active { game.report(FleetIssue.explain(error), operation: "Review fleet from \(origin) to \(target.address.display)") }
        }
    }

    private func launch(_ reviewed: JSONValue) async {
        guard !working, !game.isSubmitting, !game.pendingCommand, reviewed == terms else { return }
        guard reviewedBinding == game.binding, reviewed["intent"]["origin"].stringValue == game.selectedBodyID else {
            terms = nil
            game.report(FleetIssue.terms, operation: "Verify departure body and player binding before launch")
            return
        }
        working = true
        defer { working = false }
        do {
            _ = try await game.submit(command: ["type": "World", "action": [
                "type": "LaunchFleet", "intent": reviewed["intent"], "expected_terms_hash": reviewed["terms_hash"]
            ]])
            terms = nil
            if active { didSend(.dispatched) }
        } catch is CancellationError {
            terms = nil
        } catch {
            terms = nil
            if active {
                game.report(FleetIssue.explain(error), operation: "Dispatch fleet to \(target.address.display)")
                if game.pendingCommand, (error as? OrbitFailure)?.site != "ios.order.inflight" { didSend(.awaitingConfirmation) }
            }
        }
    }
}

private struct FleetReview: View {
    let terms: JSONValue
    let mission: FleetMission
    let now: Date

    var body: some View {
        let intent = terms["intent"]
        let travel = terms["duration_ms"].intValue ?? 0
        Section {
            LabeledContent("Mission", value: mission.name)
            LabeledContent("Flight speed", value: "\(intent["speed_percent"].intValue ?? 100)%")
            LabeledContent("One-way flight", value: FleetOrders.time(travel))
            LabeledContent("Arrival", value: time(after: travel))
            if mission != .deploy {
                let hold = terms["holding"]["duration_ms"].intValue ?? 0
                if mission == .hold { LabeledContent("Holding", value: FleetOrders.time(hold)) }
                LabeledContent("Possible return", value: time(after: 2 * travel + hold))
            }
            LabeledContent("Flight fuel") {
                ResourceAmount(resource: "deuterium", amount: FleetOrders.amount(terms["fuel"]))
            }
            LabeledContent("Cargo space", value: FleetOrders.amount(terms["maximum_payload"]))
        } header: { Text("Flight plan") } footer: { Text(mission.explanation) }
        .listRowBackground(OrbitPalette.panel)
        if mission == .destroyMoon, terms["moon_destruction"] != .null {
            let odds = terms["moon_destruction"]
            Section {
                LabeledContent("Moon destruction", value: percent(odds["moon_chance_ppm"]))
                LabeledContent("Entire fleet lost", value: percent(odds["fleet_loss_ppm"]))
            } header: { Text("Moon destruction odds") } footer: {
                Text("These odds assume a victory with every selected Dreadnought surviving combat. The fleet and its cargo can be lost whether the moon survives or falls.")
            }.listRowBackground(OrbitPalette.panel)
        }
        Section("Ships") {
            FleetShipRows(stacks: intent["ships"].arrayValue)
        }.listRowBackground(OrbitPalette.panel)
        Section {
            FleetResources(amounts: intent["cargo"])
        } header: { Text("Cargo") } footer: {
            if intent["cargo_fill"] != .null { Text("Fill amounts are estimates until departure.") }
        }
        .listRowBackground(OrbitPalette.panel)
    }

    private func time(after milliseconds: Int) -> String {
        now.addingTimeInterval(Double(milliseconds) / 1000).formatted(date: .abbreviated, time: .standard)
    }

    private func percent(_ ppm: JSONValue) -> String {
        (Double(ppm.intValue ?? 0) / 1_000_000).formatted(.percent.precision(.fractionLength(0...2)))
    }
}

struct FleetResources: View {
    var amounts: JSONValue
    var wholeUnits = false
    var body: some View {
        ForEach(FleetOrders.resources.filter { amounts[$0] != .null }, id: \.self) { resource in
            LabeledContent(resource.capitalized) {
                ResourceAmount(resource: resource, amount: FleetOrders.amount(amounts[resource], wholeUnits: wholeUnits))
            }
        }
    }
}

struct FleetShipRows: View {
    let stacks: [JSONValue]
    var body: some View {
        ForEach(stacks.indices, id: \.self) { i in
            let stack = stacks[i]
            LabeledContent(FleetOrders.name(stack["ship_type"].stringValue ?? "Ship"), value: stack["count"].stringValue ?? "—")
        }
    }
}
