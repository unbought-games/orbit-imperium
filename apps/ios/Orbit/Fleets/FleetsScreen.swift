import SwiftUI

struct FleetsScreen: View {
    @EnvironmentObject private var game: GameStore
    @State private var selectedFlight: String?
    private var traffic: JSONValue { game.overview["missions"] }
    private var own: [JSONValue] { traffic["fleets"].arrayValue.sorted { ($0["due_at"].intValue ?? 0) < ($1["due_at"].intValue ?? 0) } }
    private var incoming: [JSONValue] { traffic["incoming"].arrayValue.sorted { ($0["arrival_at"].intValue ?? 0) < ($1["arrival_at"].intValue ?? 0) } }

    var body: some View {
        List {
            Section {
                LabeledContent("Fleet slots") {
                    Text("\(own.count) / \(traffic["fleet_slots"].stringValue ?? "—")").monospacedDigit()
                }
            }.listRowBackground(OrbitPalette.panel)
            Section("Your flights") {
                if own.isEmpty {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("No fleets in flight").font(.headline)
                        Text("Choose a destination in Galaxy to send ships.").font(.subheadline).foregroundStyle(.secondary)
                    }.padding(.vertical, 6)
                }
                ForEach(own.compactMap { $0["id"].stringValue }, id: \.self) { id in
                    if let fleet = own.first(where: { $0["id"].stringValue == id }) {
                        Button { selectedFlight = id } label: {
                            HStack {
                                FleetMovementRow(fleet: fleet, overview: game.overview)
                                Spacer()
                                Image(systemName: "chevron.right").font(.caption.weight(.semibold))
                                    .foregroundStyle(.secondary).accessibilityHidden(true)
                            }.contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityIdentifier("fleet.flight.\(id)")
                    }
                }
            }.listRowBackground(OrbitPalette.panel)
            let missiles = EmpireTraffic.movements(in: game.overview).filter { $0.source == .missile }
            if !missiles.isEmpty {
                Section("Missile flights") {
                    ForEach(missiles) { flight in
                        NavigationLink { BridgeMissileDetail(id: flight.id) } label: {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(flight.mission).font(.headline)
                                Text("\(flight.leg) · \(flight.destination.name)").font(.subheadline)
                            }
                        }
                    }
                }.listRowBackground(OrbitPalette.panel)
            }
            if !incoming.isEmpty {
                Section("Incoming") {
                    ForEach(incoming.indices, id: \.self) { index in
                        FleetIncomingRow(flight: incoming[index], overview: game.overview)
                    }
                }.listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList().navigationTitle("Fleets").navigationBarTitleDisplayMode(.inline)
        .navigationDestination(item: $selectedFlight) { id in FleetDetail(id: id) }
        .refreshable { await game.refresh() }
    }
}

private struct FleetMovementRow: View {
    let fleet: JSONValue
    let overview: JSONValue

    var body: some View {
        let returning = fleet["leg"] == "Returning"
        let target = returning ? fleet["origin"] : fleet["destination"]
        let destination = returning ? fleet["intent"]["origin"] : fleet["intent"]["destination"]["id"]
        let title = FleetDisplay.location(target, id: destination, overview: overview)
        HStack(spacing: 12) {
            Image(systemName: returning ? "arrow.uturn.backward" : fleet["leg"] == "Holding" ? "shield" : "paperplane")
                .foregroundStyle(OrbitPalette.ice).frame(width: 25).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 5) {
                Text(FleetOrders.name(fleet["intent"]["mission"].stringValue ?? "Fleet")).font(.headline)
                Text("\(fleet["leg"].stringValue ?? "In flight") · \(title)").font(.subheadline)
                if let date = FleetDisplay.date(fleet["due_at"]) {
                    Text(date.formatted(date: .abbreviated, time: .standard)).font(.caption).foregroundStyle(.secondary)
                }
            }
        }.padding(.vertical, 3)
    }
}

private struct FleetIncomingRow: View {
    let flight: JSONValue
    let overview: JSONValue

    var body: some View {
        let sender = overview["player_names"][flight["sender"].stringValue ?? ""].stringValue ?? "Another player"
        let target = overview["bodies"].arrayValue.first { $0["id"] == flight["target"] }
        let to = target?["name"].stringValue ?? target.flatMap { FleetAddress($0["coordinates"])?.display } ?? "Your body"
        DisclosureGroup {
            LabeledContent("From", value: FleetDisplay.location(flight["origin"], id: flight["origin_body"], overview: overview))
            LabeledContent("To", value: to)
            let info = flight["ships"]
            switch info["visibility"].stringValue {
            case "Exact": FleetShipRows(stacks: info["ships"].arrayValue)
            case "Total", "Types":
                LabeledContent("Ships", value: info["total"].stringValue ?? "—")
                if info["visibility"] == "Types" {
                    Text(info["types"].arrayValue.compactMap(\.stringValue).map(FleetOrders.name).joined(separator: ", "))
                }
            default: Text("Ship composition unknown").foregroundStyle(.secondary)
            }
        } label: {
            VStack(alignment: .leading, spacing: 4) {
                Text("\(FleetOrders.name(flight["mission"].stringValue ?? "Fleet")) · \(to)").font(.headline)
                Text(sender).font(.subheadline)
                if let arrival = FleetDisplay.date(flight["arrival_at"]) {
                    Text(arrival.formatted(date: .abbreviated, time: .standard)).font(.caption).foregroundStyle(.secondary)
                }
            }.padding(.vertical, 3)
        }
    }
}

struct FleetDetail: View {
    @EnvironmentObject private var game: GameStore
    let id: String
    @State private var confirmingRecall = false
    @State private var submitting = false

    init(id: String, reviewRecall: Bool = false) {
        self.id = id
        _confirmingRecall = State(initialValue: reviewRecall)
    }

    private var fleet: JSONValue? {
        game.overview["missions"]["fleets"].arrayValue.first { $0["id"].stringValue == id }
    }

    var body: some View {
        List {
            if let fleet {
                if fleet["can_recall"] == true && confirmingRecall { recallControls(fleet) }
                Section {
                    LabeledContent("Mission", value: FleetOrders.name(fleet["intent"]["mission"].stringValue ?? "Fleet"))
                    LabeledContent("Status", value: fleet["leg"].stringValue ?? "In flight")
                    LabeledContent(fleet["leg"] == "Returning" ? "Returning to" : "Origin", value: FleetDisplay.location(fleet["origin"], id: fleet["intent"]["origin"], overview: game.overview))
                    LabeledContent(fleet["leg"] == "Returning" ? "Original target" : "Destination", value: FleetDisplay.location(fleet["destination"], id: fleet["intent"]["destination"]["id"], overview: game.overview))
                    if let date = FleetDisplay.date(fleet["due_at"]) {
                        let deadline = fleet["leg"] == "Returning" ? "Returns" : fleet["leg"] == "Holding" ? "Hold ends" : "Arrives"
                        LabeledContent(deadline, value: date.formatted(date: .abbreviated, time: .standard))
                    }
                    if let speed = fleet["intent"]["speed_percent"].intValue {
                        LabeledContent("Speed", value: "\(speed)%")
                    }
                    if fleet["attack_group"] != .null { Label("Alliance attack · shared arrival", systemImage: "person.3") }
                    BridgeCreateGroup(fleet: fleet)
                    LabeledContent("Fuel paid") { ResourceAmount(resource: "deuterium", amount: FleetOrders.amount(fleet["paid_fuel"])) }
                }.listRowBackground(OrbitPalette.panel)
                Section("Ships") { FleetShipRows(stacks: fleet["ships"].arrayValue) }.listRowBackground(OrbitPalette.panel)
                Section("Cargo") { FleetResources(amounts: fleet["cargo"]) }.listRowBackground(OrbitPalette.panel)
                if fleet["can_recall"] == true && !confirmingRecall {
                    recallControls(fleet)
                }

            } else {
                Label("This fleet is no longer in flight.", systemImage: "flag.checkered").listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList().navigationTitle("Flight details").navigationBarTitleDisplayMode(.inline)
        .refreshable { await game.refresh() }
    }

    @ViewBuilder private func recallControls(_ fleet: JSONValue) -> some View {
        if confirmingRecall {
            Section("Recall this fleet?") {
                Text("Ships and cargo will return to their departure body. Fuel already spent will not be refunded.")
                if let launched = FleetDisplay.date(fleet["launched_at"]), let duration = fleet["duration_ms"].intValue {
                    let now = game.serverNow
                    let travel = fleet["leg"] == "Holding" ? Double(duration) / 1000 : max(0, now.timeIntervalSince(launched))
                    LabeledContent("Estimated return", value: now.addingTimeInterval(travel).formatted(date: .abbreviated, time: .standard))
                }
                OrbitPrimaryButton(title: "Confirm recall", busy: submitting) { Task { await recall() } }
                    .disabled(game.isSubmitting || game.pendingCommand || submitting)
                    .accessibilityIdentifier("fleet.confirmRecall")
                Button("Keep flying") { confirmingRecall = false }
                    .buttonStyle(.borderless).disabled(submitting)
            }.listRowBackground(OrbitPalette.panel)
        } else {
            Section {
                Button { confirmingRecall = true } label: {
                    Label("Recall fleet", systemImage: "arrow.uturn.backward")
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .foregroundStyle(OrbitPalette.ice).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(game.isSubmitting || game.pendingCommand || submitting)
                .accessibilityIdentifier("fleet.recall")
            }.listRowBackground(OrbitPalette.panel)
        }
    }

    private func recall() async {
        guard fleet?["can_recall"] == true, !submitting, !game.isSubmitting, !game.pendingCommand else { return }
        submitting = true
        defer { submitting = false }
        do {
            _ = try await game.submit(command: ["type": "World", "action": ["type": "RecallMission", "fleet": .string(id)]])
            confirmingRecall = false
        } catch is CancellationError {
        } catch {
            game.report(FleetIssue.explain(error), operation: "Recall fleet \(id)")
        }
    }
}

enum FleetDisplay {
    static func date(_ timestamp: JSONValue) -> Date? {
        timestamp.intValue.map { Date(timeIntervalSince1970: Double($0) / 1000) }
    }
    static func location(_ coordinates: JSONValue, id: JSONValue, overview: JSONValue) -> String {
        let bodies = overview["bodies"].arrayValue + overview["destinations"].arrayValue
        let name = bodies.first { $0["id"] == id }?["name"].stringValue
        return [name, FleetAddress(coordinates)?.display].compactMap { $0 }.joined(separator: " ")
    }
}
