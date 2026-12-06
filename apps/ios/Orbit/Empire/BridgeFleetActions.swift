import SwiftUI

struct BridgeCreateGroup: View {
    @EnvironmentObject private var game: GameStore
    @State private var submitting = false
    let fleet: JSONValue

    var body: some View {
        if fleet["intent"]["mission"] == "Attack", fleet["leg"] == "Outbound", fleet["can_recall"] == true,
           fleet["attack_group"] == .null, let due = FleetDisplay.date(fleet["due_at"]),
           EmpireTraffic.enabled("AllianceAttacks", in: game.overview) {
            TimelineView(.periodic(from: .now, by: 1)) { _ in
                if game.serverNow < due {
                    Button {
                        Task { await create() }
                    } label: {
                        Label(submitting ? "Creating attack group…" : "Create attack group", systemImage: "person.3")
                            .frame(minHeight: 44)
                    }
                    .disabled(submitting || game.pendingCommand || game.isSubmitting)
                }
            }
        }
    }

    private func create() async {
        guard !submitting, let id = fleet["id"].stringValue, let due = FleetDisplay.date(fleet["due_at"]),
              game.serverNow < due else { return }
        submitting = true
        defer { submitting = false }
        do {
            _ = try await game.submit(command: ["type":"World", "action":["type":"CreateAttackGroup","fleet":.string(id)]])
        } catch {
            game.report(FleetIssue.explain(error), operation: "Create attack group for flight \(id)")
        }
    }
}

struct BridgeMissileDetail: View {
    @EnvironmentObject private var game: GameStore
    let id: String

    var body: some View {
        List {
            if let flight = EmpireTraffic.movements(in: game.overview).first(where: { $0.id == id && $0.source == .missile }) {
                Section {
                    LabeledContent("Status", value: flight.hostile ? "Incoming · Hostile" : "Outbound")
                    LabeledContent("Interplanetary missiles", value: flight.record["count"].stringValue ?? "—")
                    if let sender = flight.sender {
                        let name = game.overview["player_names"][sender].stringValue ?? "Commander"
                        NavigationLink("From \(name)") {
                            ReportPlayerProfile(playerID: sender, name: name, alliance: .null, sourceOverride: ["type":"Incoming"])
                        }
                    }
                    BridgeFlightRoute(flight: flight, tint: flight.hostile ? .orange : OrbitPalette.ice)
                    if let due = flight.due { LabeledContent("Impact", value: due.formatted(date: .abbreviated, time: .standard)) }
                    if !flight.hostile { Text("Cannot be recalled.").foregroundStyle(OrbitPalette.muted) }
                }.listRowBackground(OrbitPalette.panel)
            } else {
                Label("This missile flight is complete.", systemImage: "flag.checkered")
                    .listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList().navigationTitle("Missile attack").navigationBarTitleDisplayMode(.inline)
        .refreshable { await game.refresh() }
    }
}
