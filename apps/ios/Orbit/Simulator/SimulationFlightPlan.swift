import SwiftUI

private struct SimulationFlight: Equatable {
    let origin: String
    let owner: String
    let target: JSONValue
    let ships: [String: String]
    let speed: Int
    let profile: JSONValue

    init?(report: JSONValue, context: SimulationContext, draft: SimulationDraft, speed: Int) {
        let participant = SimulationParticipant.primary(.attacker)
        var ships: [String: String] = [:]
        for field in context.fields(participant, imported: false) where field.kind == "Ship" {
            guard let n = SimulationDraft.number(draft.value(field, participant), max: Int.max) else { return nil }
            if n > 0 { ships[field.name] = String(n) }
        }
        let target = report["target"]
        guard !ships.isEmpty, let origin = context.body["id"].stringValue,
              let owner = context.view["binding"]["player"].stringValue,
              ["Moon", "Planet"].contains(target["kind"].stringValue ?? ""),
              FleetAddress(target["coordinates"]) != nil, target["owner"].stringValue != nil,
              target["body"].stringValue != nil else { return nil }
        self.origin = origin
        self.owner = owner
        self.target = target
        self.ships = ships
        self.speed = speed
        self.profile = context.view["profile_hash"]
    }

    var destination: JSONValue {
        ["type": "Body", "id": target["body"], "expected_owner": target["owner"], "expected_kind": target["kind"]]
    }

    func shortage(_ context: SimulationContext) -> String? {
        for id in ships.keys.sorted() {
            let stationed = context.stationed(["kind": "Ship", "id": .string(id)])
            if let chosen = ships[id], (Int64(chosen) ?? 0) > (Int64(stationed) ?? 0) {
                return "\(FleetOrders.name(id)) · \(chosen) selected, \(stationed) stationed. Reduce the attacking fleet to review this attack."
            }
        }
        return nil
    }

    @MainActor func estimate(_ game: GameStore) async throws -> JSONValue {
        let resolved = try await game.query("world", fields: ["type": "ResolveDestination", "selection": [
            "type": "BodyAt", "kind": target["kind"], "coordinates": target["coordinates"]
        ]])["data"]
        try Task.checkCancellation()
        guard resolved == destination else {
            throw OrbitFailure(site: "ios.simulation.observedTarget", message: "The target changed. Open a newer espionage report to plan this attack.",
                               detail: "Resolved body, owner or kind no longer matches the espionage observation.")
        }
        var manifest = FleetManifest()
        manifest.ships = ships
        manifest.speed = speed
        let intent = manifest.intent(origin: origin, owner: owner, destination: resolved, mission: .attack)
        let terms = try await game.query("world", fields: ["type": "FleetEstimate", "intent": intent])["data"]
        var returned = terms["intent"].objectValue
        returned["ships"] = .array(terms["intent"]["ships"].arrayValue.sorted { ($0["ship_type"].stringValue ?? "") < ($1["ship_type"].stringValue ?? "") })
        guard terms["estimate"] == true, terms["profile_hash"] == profile, JSONValue.object(returned) == intent,
              let duration = terms["duration_ms"].intValue, (0...9_007_199_254_740_991).contains(duration),
              SimulationResults.amount(terms["fuel"]) != nil else {
            throw OrbitFailure.invalid("ios.simulation.flightEstimate", "FleetEstimate did not match the requested attack, rules or flight terms.")
        }
        return terms
    }
}

struct SimulationFlightPlan: View {
    @EnvironmentObject private var game: GameStore
    let report: JSONValue
    let context: SimulationContext
    let draft: SimulationDraft
    @State private var speed = 100
    @AppStorage private var expanded: Bool
    @State private var estimate: JSONValue?
    @State private var failed = false
    @State private var attempt = 0

    init(report: JSONValue, context: SimulationContext, draft: SimulationDraft) {
        self.report = report
        self.context = context
        self.draft = draft
        let player = context.view["binding"]["player"].stringValue ?? ""
        _expanded = AppStorage(wrappedValue: true, "orbit.simulator.\(player).plan-attack")
    }

    var body: some View {
        let flight = SimulationFlight(report: report, context: context, draft: draft, speed: speed)
        Section {
            DisclosureGroup("Plan attack", isExpanded: $expanded) {
                Picker("Flight speed", selection: $speed) {
                    ForEach(Array(stride(from: 100, through: 10, by: -10)), id: \.self) { Text("\($0)%").tag($0) }
                }
                if let flight {
                    if let estimate, let ms = estimate["duration_ms"].intValue {
                        LabeledContent("To destination", value: FleetOrders.time(ms))
                        LabeledContent("Round trip", value: FleetOrders.time(ms * 2))
                        LabeledContent("Back at", value: game.serverNow.addingTimeInterval(Double(ms) / 500).formatted(date: .abbreviated, time: .standard))
                        LabeledContent("Flight fuel") {
                            ResourceAmount(resource: "deuterium", amount: FleetOrders.amount(estimate["fuel"]))
                        }
                        if (SimulationResults.amount(estimate["fuel"]) ?? 0) > (SimulationResults.amount(context.body["amounts"]["deuterium"]) ?? 0) {
                            Text("Insufficient deuterium for this flight.").font(.footnote).foregroundStyle(.orange)
                        }
                    } else if failed {
                        Button("Retry flight estimate") { attempt += 1 }
                    } else {
                        ProgressView("Estimating flight")
                    }
                    if let shortage = flight.shortage(context) {
                        Text(shortage).font(.footnote).foregroundStyle(.secondary)
                    }
                    NavigationLink {
                        FleetAttackScreen(coordinates: flight.target["coordinates"], kind: flight.target["kind"].stringValue ?? "Planet",
                                         bodyID: flight.target["body"].stringValue, ownerID: flight.target["owner"].stringValue,
                                         ships: flight.ships, speed: flight.speed)
                    } label: { Text("Review attack") }
                        .disabled(flight.shortage(context) != nil)
                        .accessibilityIdentifier("sim.reviewAttack")
                } else { Text("Select attacking ships to estimate the flight.").font(.footnote).foregroundStyle(.secondary) }
            }.accessibilityIdentifier("sim.flight")
        }
        .listRowBackground(OrbitPalette.panel)
        .task(id: EstimateRequest(flight: expanded ? flight : nil, attempt: attempt, revision: game.revision)) {
            estimate = nil
            failed = false
            guard expanded, let flight else { return }
            do {
                let value = try await flight.estimate(game)
                try Task.checkCancellation()
                estimate = value
            } catch {
                guard !Task.isCancelled, !(error is CancellationError) else { return }
                failed = true
                game.report(FleetIssue.explain(error), operation: "Estimate attack from \(flight.origin) to observed \(flight.target["kind"].stringValue ?? "body")")
            }
        }
    }

    private struct EstimateRequest: Equatable {
        let flight: SimulationFlight?
        let attempt: Int
        let revision: String
    }
}
