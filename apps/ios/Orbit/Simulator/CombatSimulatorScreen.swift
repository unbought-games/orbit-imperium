import SwiftUI

struct CombatSimulatorScreen: View {
    @EnvironmentObject private var game: GameStore
    var report: JSONValue? = nil
    var reportID: String? = nil
    var names: JSONValue = .null
    var alliances: JSONValue = .null

    var body: some View {
        SimulationSetup(report: report, reportID: reportID, names: names, alliances: alliances)
            .id([game.player?.account, game.player?.universe, game.player?.player, game.player?.epoch, game.overview["profile_hash"].stringValue])
    }
}

private struct SimulationSetup: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    let report: JSONValue?
    let reportID: String?
    let names: JSONValue
    let alliances: JSONValue
    @State private var draft = SimulationDraft()
    @State private var includeShips = false
    @State private var importID: UUID?
    private var importing: Bool { importID != nil }
    @State private var locationRoute: SimulationLocationRoute?
    @State private var result: SimulationResults?
    @State private var showResult = false
    @State private var running = false
    @State private var runID: UUID?

    private var activeReport: JSONValue? { draft.attached ? report : nil }
    private var context: SimulationContext { .init(view: game.overview, body: game.selectedBody, report: activeReport) }

    var body: some View {
        let context = context
        let plan = draft.prepare(context)
        List {
            Section {
                location("Origin", body: context.body, player: game.player?.player, fallback: "You")
                if let activeReport {
                    let target = activeReport["target"]
                    location("Target", body: target, player: target["owner"].stringValue, fallback: "Observed player")
                    if let observed = FleetDisplay.date(activeReport["observed_at"]) {
                        Button { dismiss() } label: {
                            LabeledContent("Espionage report", value: observed.formatted(date: .abbreviated, time: .shortened))
                        }.accessibilityHint("Return to the espionage report")
                    }
                }
            }.listRowBackground(OrbitPalette.panel)

            Section {
                ForEach(draft.participants) { participant in
                    NavigationLink {
                        SimulationForceEditor(participant: participant, draft: $draft, context: context,
                                              outcomes: result?.units(participant.side) ?? [])
                    } label: {
                        HStack {
                            Text(participant.title)
                            Spacer()
                            let n = draft.units(participant, in: context)
                            Text("\(n.formatted()) \(n == 1 ? "unit" : "units")")
                                .foregroundStyle(.secondary).monospacedDigit()
                        }
                    }.accessibilityIdentifier("sim.force.\(participant.id)")
                    .swipeActions {
                        if !participant.primary { Button("Remove", role: .destructive) { draft.remove(participant) } }
                    }
                }
                Menu {
                    ForEach(SimulationSide.allCases, id: \.self) { side in
                        Button(side == .attacker ? "Add attacking fleet" : "Add defending fleet") { draft.add(side) }
                            .disabled(draft.allies.filter { $0.side == side }.count >= side.limit)
                    }
                } label: { Label("Add allied fleet", systemImage: "plus") }
                .accessibilityIdentifier("sim.addAlly")
            } header: { Text("Forces") }
            .listRowBackground(OrbitPalette.panel).disabled(running || importing)

            Section {
                SimulatorDisclosure(player: game.player?.player ?? "", section: "import-defender", initial: false) {
                    Text("Replaces the primary defender’s technology and forces. Attacker and allied fleets keep their entries.").font(.footnote).foregroundStyle(.secondary)
                    Toggle("Include stationed ships", isOn: $includeShips)
                    Button(importing ? "Importing…" : "Replace defender") { Task { await importColony() } }
                        .disabled(importing)
                        .accessibilityIdentifier("sim.importColony")
                    if let source = draft.imported {
                        Text("Imported from \(source)").font(.footnote).foregroundStyle(.secondary)
                    }
                    if activeReport != nil && draft.imported != nil {
                        Button("Replace defender from report") { draft.restoreReport() }
                    }
                } heading: {
                    Text("Use my \(context.body["kind"] == "Moon" ? "moon" : "planet") as defender")
                }.accessibilityIdentifier("sim.import")
                if activeReport != nil {
                    Button("Clear espionage report") { draft.clearReport(in: context) }
                        .accessibilityHint("Keeps the entered fleets and removes the observed location and loot.")
                }
            }.listRowBackground(OrbitPalette.panel).disabled(running || importing)

            Section {
                OrbitPrimaryButton(title: running ? "Simulating…" : "Simulate", busy: running) {
                    if case let .success(inputs) = plan { Task { await run(inputs: inputs) } }
                }.disabled((try? plan.get()) == nil || running || importing)
                    .accessibilityIdentifier("sim.run")
                if result != nil {
                    Button("View results") { showResult = true }.accessibilityIdentifier("sim.viewResults")
                }
            } footer: {
                if case let .failure(error) = plan { Text(error.message) }
            }.listRowBackground(OrbitPalette.panel)

            if let report = activeReport {
                SimulationFlightPlan(report: report, context: context, draft: draft)
            }
        }
        .fleetList().navigationTitle("Combat simulator").navigationBarTitleDisplayMode(.inline)
        .navigationDestination(isPresented: $showResult) {
            if let result { SimulationResultScreen(result: result) }
        }
        .navigationDestination(item: $locationRoute) { route in
            switch route {
            case .origin: EmpireScreen()
            case let .galaxy(at, moon): GalaxyScreen(coordinates: at.json, kind: moon ? .moon : .planet)
            case let .profile(report, player, name):
                ReportPlayerProfile(reportID: report, playerID: player, name: name, alliance: alliances[player])
            }
        }
        .onChange(of: draft) { _, _ in invalidate() }
        .onChange(of: game.selectedBodyID) { _, _ in invalidate() }
        .onChange(of: game.overview["research"]) { _, _ in invalidate() }
        .onDisappear {
            importID = nil
            if running { invalidate() }
        }
    }

    private enum SimulationLocationRoute: Hashable {
        case origin, galaxy(FleetAddress, moon: Bool), profile(String, String, String)
    }

    private func location(_ label: String, body: JSONValue, player: String?, fallback: String) -> some View {
        let owner = player.flatMap { names[$0].stringValue ?? game.overview["player_names"][$0].stringValue } ?? fallback
        let owned = label == "Origin"
        let at = FleetAddress(body["coordinates"])
        return LabeledContent {
            VStack(alignment: .trailing, spacing: 4) {
                if owned {
                    Button(ColonyLabel.name(body)) { locationRoute = .origin }
                        .buttonStyle(.borderless).accessibilityLabel("Open \(ColonyLabel.name(body))")
                } else { Text(ColonyLabel.name(body)).foregroundStyle(.primary) }
                HStack(spacing: 4) {
                    Text(body["kind"].stringValue ?? "").foregroundStyle(.secondary)
                    if let player, let reportID, activeReport != nil {
                        Button(owner) { locationRoute = .profile(reportID, player, owner) }.buttonStyle(.borderless)
                            .accessibilityLabel("View \(owner)'s empire dossier")
                    } else { Text(owner).foregroundStyle(.secondary) }
                    if let at {
                        Button(at.display) { locationRoute = .galaxy(at, moon: body["kind"] == "Moon") }
                            .buttonStyle(.borderless).accessibilityLabel("View \(label.lowercased()) at \(at.display) in Galaxy")
                    }
                }.font(.caption)
            }
        } label: { Text(label) }
    }

    private func invalidate() {
        showResult = false
        result = nil
        runID = nil
        running = false
    }

    private func importColony() async {
        guard !importing else { return }
        let token = UUID()
        importID = token
        defer { if importID == token { importID = nil } }
        let origin = game.selectedBodyID
        do {
            try await game.reloadView()
            guard importID == token, game.selectedBodyID == origin else { return }
            try draft.useColony(in: context, includeShips: includeShips)
        } catch let error as SimulationProblem {
            game.report(OrbitFailure(site: "ios.simulation.import", message: error.message, detail: "Owned defender import rejected for \(origin)"), operation: "Import defender from current colony")
        } catch {
            if importID == token { game.report(error, operation: "Refresh colony for defender import") }
        }
    }

    private func run(inputs: JSONValue) async {
        guard !running else { return }
        let token = UUID()
        runID = token
        running = true
        let profile = game.overview["profile_hash"]
        defer { if token == runID { running = false } }
        do {
            let response = try await game.query("combat-simulation", fields: ["inputs": inputs])
            guard runID == token, game.overview["profile_hash"] == profile else { return }
            let blocked = draft.imported == nil ? activeReport?["target"]["kind"] == "Moon" : draft.importedMoonBlocked
            result = try SimulationResults(response: response, inputs: inputs, profile: profile, moonBlocked: blocked)
            showResult = true
        } catch {
            if token == runID { game.report(error, operation: "Run combat simulation") }
        }
    }
}

private struct SimulationForceEditor: View {
    @Environment(\.dismiss) private var dismiss
    let participant: SimulationParticipant
    @Binding var draft: SimulationDraft
    let context: SimulationContext
    let outcomes: [SimulationUnitResult]
    @FocusState private var focused: String?

    var body: some View {
        let fields = context.fields(participant, imported: draft.imported != nil)
        List {
            ForEach(["Technologies", "Military ships", "Civil ships", "Defenses"], id: \.self) { group in
                let members = fields.filter { $0.group == group }
                if !members.isEmpty {
                    if participant.side == .defender && group != "Technologies" {
                        Section {
                            SimulatorDisclosure(player: context.view["binding"]["player"].stringValue ?? "",
                                                section: "\(participant.side.rawValue)-\(participant.slot ?? 0)-\(group)") {
                                ForEach(members) { field in row(field) }
                            } heading: {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(group)
                                    Text(groupSummary(members)).font(.caption).foregroundStyle(.secondary)
                                }
                            }
                        }.listRowBackground(OrbitPalette.panel)
                    } else {
                        Section(group) { ForEach(members) { field in row(field) } }
                            .listRowBackground(OrbitPalette.panel)
                    }
                }
            }
            if !participant.primary {
                Section {
                    Button("Remove allied fleet", role: .destructive) { draft.remove(participant); dismiss() }
                }.listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList().navigationTitle(participant.title).navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItemGroup(placement: .keyboard) {
                Spacer()
                Button("Done") { focused = nil }
            }
        }
    }

    private func groupSummary(_ fields: [SimulationField]) -> String {
        let values = fields.map { SimulationDraft.number(draft.value($0, participant)) }
        let total = values.compactMap { $0 }.reduce(0, +)
        let unknown = fields.filter { $0.source == "Report" && $0.initial == nil && draft.edits[participant.id]?[$0.id] == nil }.count
        return ["\(total.formatted()) units", unknown > 0 ? "\(unknown) not observed" : nil,
                values.contains(nil) ? "Invalid entries" : nil].compactMap { $0 }.joined(separator: " · ")
    }

    private func row(_ field: SimulationField) -> some View {
        let raw = draft.value(field, participant)
        let valid = SimulationDraft.number(raw, max: field.maximum) != nil
        return HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 3) {
                Text(field.label)
                if let available = field.available {
                    Button("\(DevelopFormat.amount(available, micro: false)) available") { fill(field, available) }
                        .font(.caption).buttonStyle(.borderless)
                        .accessibilityLabel("Use all \(available) available \(field.label)")
                } else if !field.annotation(raw).isEmpty {
                    Text(field.annotation(raw)).font(.caption).foregroundStyle(.secondary)
                }
                if !valid { Text("Enter 0–\(field.maximum.formatted()).").font(.caption).foregroundStyle(.orange) }
                if participant.primary, let outcome = outcomes.first(where: { $0.item == field.item }) {
                    Text("\(outcome.remaining.formatted(.number.precision(.fractionLength(0...1)))) remaining on average")
                        .font(.caption).foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 0)
            TextField("0", text: Binding(get: {
                let value = draft.value(field, participant)
                return focused == field.id && value == "0" ? "" : value
            }, set: { draft.set($0, field, participant) }))
                .keyboardType(.numberPad).focused($focused, equals: field.id)
                .multilineTextAlignment(.trailing).textFieldStyle(.roundedBorder).monospacedDigit().frame(width: 72)
                .accessibilityIdentifier("sim.\(participant.id).\(field.name)")
                .accessibilityLabel("\(participant.title) \(field.label)")
                .onChange(of: focused) { old, new in
                    if old == field.id, new != field.id, draft.value(field, participant).isEmpty { draft.set("0", field, participant) }
                }
            if let available = field.available {
                Button { fill(field, available) } label: {
                    Image(systemName: "arrow.left.to.line").frame(width: 44, height: 44)
                }.buttonStyle(.borderless).accessibilityLabel("Add all \(field.label)")
                    .accessibilityIdentifier("sim.fill.\(field.name)")
            }
        }
        .frame(minHeight: 44)
    }

    private func fill(_ field: SimulationField, _ count: String) {
        focused = nil
        draft.set(count, field, participant)
    }
}
