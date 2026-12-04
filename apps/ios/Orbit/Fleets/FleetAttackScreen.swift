import SwiftUI

/// Re-resolve the system at the handoff. A report about a former colony must never target its replacement.
struct FleetAttackScreen: View {
    @EnvironmentObject private var game: GameStore
    let coordinates: JSONValue
    let kind: String
    let bodyID: String?
    let ownerID: String?
    var ships: [String: String] = [:]
    var speed: Int = 100

    @State private var target: FleetTarget?
    @State private var origin = ""
    @State private var loading = true
    @State private var sent: FleetSubmissionResult?
    @State private var retry = 0

    var body: some View {
        Group {
            if let sent {
                List {
                    Text(sent == .dispatched ? "Fleet dispatched." : "Orbit is checking whether this fleet was dispatched.")
                    NavigationLink("View fleets") { FleetsScreen() }
                }.fleetList().navigationTitle("Fleet")
            } else if let target {
                FleetDispatchScreen(target: target, origin: origin, mission: .attack, ships: ships, speed: speed,
                                    reviewOnOpen: !ships.isEmpty) { sent = $0 }
            } else if loading {
                ProgressView("Checking target").frame(maxWidth: .infinity, maxHeight: .infinity).gamePageHeader()
            } else {
                ContentUnavailableView {
                    Label("Target unavailable", systemImage: "scope")
                } actions: {
                    Button("Check again") { retry += 1 }
                    NavigationLink("Open Galaxy") { GalaxyScreen(coordinates: coordinates) }
                }.gamePageHeader()
            }
        }
        .task(id: retry) { await resolve() }
    }

    private func resolve() async {
        let departure = game.selectedBodyID, binding = game.binding
        loading = true
        defer { if !Task.isCancelled { loading = false } }
        do {
            guard let address = FleetAddress(coordinates), let bodyKind = FleetTarget.Kind(rawValue: kind),
                  [.planet, .moon].contains(bodyKind) else { throw FleetIssue.destination }
            let response = try await game.query("world", fields: ["type": "Galaxy", "galaxy": .int(Int64(address.galaxy)),
                                                                 "system": .int(Int64(address.system))])
            try Task.checkCancellation()
            guard binding == game.binding, departure == game.selectedBodyID else { throw FleetIssue.destination }
            let system = response["data"]
            guard system["galaxy"].intValue == address.galaxy, system["system"].intValue == address.system,
                  let position = system["positions"].arrayValue.first(where: { FleetAddress($0["coordinates"]) == address }),
                  let current = FleetOrders.targets(position: position, galaxy: system, overview: game.overview, origin: departure)
                    .first(where: { $0.kind == bodyKind }),
                  bodyID == nil || current.identity.stringValue == bodyID, ownerID == nil || current.owner.stringValue == ownerID
            else { throw FleetIssue.destination }
            guard current.missions.contains(.attack) else {
                throw OrbitFailure(site: "ios.simulation.attack.ineligible",
                                   message: "This target is unavailable for attack. Choose another target in Galaxy.",
                                   detail: "Current attack capability or target eligibility failed at \(address.display)")
            }
            origin = departure
            target = current
        } catch {
            if !Task.isCancelled { game.report(error, operation: "Prepare simulated attack") }
        }
    }
}
