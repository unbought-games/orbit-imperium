import SwiftUI

struct ReportContextActions: View {
    @EnvironmentObject private var game: GameStore
    let payload: JSONValue
    let reportID: String
    let names: JSONValue
    let alliances: JSONValue
    private var kind: String { payload["kind"].stringValue ?? "" }
    var body: some View {
        switch kind {
        case "Espionage":
            Section {
                NavigationLink { CombatSimulatorScreen(report: payload, reportID: reportID, names: names, alliances: alliances) } label: { Label("Simulate combat", systemImage: "scope") }
                if game.overview["capabilities"].arrayValue.contains(where: { $0["capability"] == "Attack" && $0["enabled"] == true }) {
                    draft("Prepare attack", .attack)
                }
            }.listRowBackground(OrbitPalette.panel)
        case "Combat":
            if ReportObservation.positive(payload["debris"]) {
                Section { draft("Prepare harvest", .harvest) }.listRowBackground(OrbitPalette.panel)
            }
        case "Colonized":
            if let bodyID = payload["body"].stringValue {
                Section {
                    if owned(bodyID) {
                        NavigationLink("Open colony resources") { ResourcesScreen().onAppear { game.selectBody(bodyID) } }
                    }
                    draft("Prepare transport to colony", .transport)
                    draft("Prepare deployment to colony", .deploy)
                }.listRowBackground(OrbitPalette.panel)
            }
        case "MoonCreated":
            if let bodyID = payload["body"].stringValue, owned(bodyID) {
                Section {
                    NavigationLink("Inspect moon buildings") { FacilitiesScreen().onAppear { game.selectBody(bodyID) } }
                }.listRowBackground(OrbitPalette.panel)
            }
        case "SiteEncounter":
            Section {
                if let fleet = payload["fleet"].stringValue, game.overview["missions"]["fleets"].arrayValue.contains(where: { $0["id"].stringValue == fleet }) {
                    NavigationLink("Follow returning fleet") { FleetDetail(id: fleet) }
                }
                NavigationLink("Open briefing") { ReportBriefing(siteID: payload["site"].stringValue ?? "") }
            }.listRowBackground(OrbitPalette.panel)
        default: EmptyView()
        }
    }
    private func owned(_ id: String) -> Bool { game.bodies.contains { $0["id"].stringValue == id } }
    private func draft(_ title: String, _ mission: FleetMission) -> some View {
        NavigationLink(title) { ReportFleetDraft(payload: payload, mission: mission) }
    }
}

struct ReportFleetSelection {
    let origin: String
    let target: FleetTarget
    let ships: [String: String]

    static func destination(payload: JSONValue, mission: FleetMission) -> JSONValue {
        switch mission {
        case .attack: payload["target"]["coordinates"]
        case .harvest: payload["target"]
        default: payload["destination_coordinates"]
        }
    }
    static func resolve(payload: JSONValue, mission: FleetMission, galaxy: JSONValue, overview: JSONValue, origin: String) throws -> Self {
        let coords = destination(payload: payload, mission: mission)
        guard let address = FleetAddress(coords), galaxy["galaxy"].intValue == address.galaxy, galaxy["system"].intValue == address.system,
              let pos = galaxy["positions"].arrayValue.first(where: { $0["coordinates"] == coords }) else { throw FleetIssue.destination }
        let targets = FleetOrders.targets(position: pos, galaxy: galaxy, overview: overview, origin: origin)
        let spy = payload["target"]
        let target = targets.first { target in
            guard target.missions.contains(mission) else { return false }
            switch mission {
            case .attack: return target.identity == spy["body"] && target.owner == spy["owner"] && target.kind.rawValue == spy["kind"].stringValue
            case .harvest: return target.kind == .debris
            case .transport, .deploy: return target.kind == .planet && target.identity == payload["body"] && target.owner == overview["binding"]["player"]
            default: return false
            }
        }
        guard let target else { throw FleetIssue.destination }
        var ships: [String: String] = [:]
        if mission == .harvest {
            let body = overview["bodies"].arrayValue.first { $0["id"].stringValue == origin } ?? .null
            let catalog = overview["catalog"]
            let inventory = FleetOrders.inventory(body: body, catalog: catalog)
            let recycler = catalog.arrayValue.first { $0["key"]["kind"] == "Ship" && $0["key"]["id"] == "Recycler" }
            let capacity = min(recycler?["ship_statistics"]["propulsion"]["cargo_capacity"].stringValue.flatMap(Int64.init) ?? 0, 20_000)
            let available = inventory["Recycler"] ?? 0
            if capacity > 0 && available > 0 {
                let total = FleetOrders.resources.compactMap { target.stock[$0].stringValue.flatMap { Decimal(string: $0) } }.reduce(0, +)
                var raw = total / Decimal(capacity), rounded = Decimal()
                NSDecimalRound(&rounded, &raw, 0, .up)
                let suggested = min(rounded, Decimal(available))
                if suggested > 0 { ships["Recycler"] = NSDecimalNumber(decimal: suggested).stringValue }
            }
        }
        return .init(origin: origin, target: target, ships: ships)
    }
}

private struct ReportFleetDraft: View {
    @EnvironmentObject private var game: GameStore
    let payload: JSONValue
    let mission: FleetMission
    @State private var draft: ReportFleetSelection?
    @State private var failure = false
    @State private var sent: FleetSubmissionResult?
    @State private var generation = 0

    var body: some View {
        Group {
            if let sent {
                List {
                    Section {
                        Text(sent == .dispatched ? "Fleet dispatched." : "Orbit is checking your flight. Check Fleets before submitting another order.")
                        NavigationLink("Open Fleets") { FleetsScreen() }
                    }.listRowBackground(OrbitPalette.panel)
                }.fleetList().navigationTitle("Flight status")
            } else if let draft {
                FleetDispatchScreen(target: draft.target, origin: draft.origin, mission: mission, ships: draft.ships) { sent = $0 }
            } else if failure {
                List { Button("Check destination again") { generation += 1 }.listRowBackground(OrbitPalette.panel) }
                    .fleetList().navigationTitle("Prepare fleet")
            } else { ProgressView("Checking destination").frame(maxWidth: .infinity, maxHeight: .infinity).gamePageHeader().navigationTitle("Prepare fleet") }
        }
        .navigationBarTitleDisplayMode(.inline)
        .task(id: generation) { if draft == nil { await load() } }
    }
    private func load() async {
        failure = false
        do {
            guard let at = FleetAddress(ReportFleetSelection.destination(payload: payload, mission: mission)) else { throw FleetIssue.destination }
            let origin: String
            if payload["kind"] == "Colonized" {
                guard let id = payload["origin"].stringValue, game.bodies.contains(where: { $0["id"].stringValue == id }) else { throw FleetIssue.destination }
                origin = id
            } else { origin = game.selectedBodyID }
            let observedOrigin = game.selectedBodyID
            let response = try await game.query("world", fields: ["type":"Galaxy","galaxy":.int(Int64(at.galaxy)),"system":.int(Int64(at.system))])
            try Task.checkCancellation()
            guard game.selectedBodyID == observedOrigin else { throw FleetIssue.destination }
            let result = try ReportFleetSelection.resolve(payload: payload, mission: mission, galaxy: response["data"], overview: game.overview, origin: origin)
            game.selectBody(origin)
            draft = result
        } catch {
            if !Task.isCancelled { failure = true; game.report(error, operation: "Prepare \(mission.name) from report") }
        }
    }
}

private struct ReportBriefing: View {
    @EnvironmentObject private var game: GameStore
    let siteID: String
    @State private var tutorial: JSONValue?
    @State private var failed = false
    @State private var attempt = 0

    var body: some View {
        List {
            if let tutorial {
                let site = tutorial["sites"].arrayValue.first { $0["site"]["destination"]["selection"]["id"].stringValue == siteID }
                if let site {
                    Section(site["title"].stringValue ?? "Personal site") {
                        if let text = site["briefing"].stringValue { Text(text) }
                        if site["site"]["retired"] == true { Text("This opportunity has ended.").foregroundStyle(.secondary) }
                    }.listRowBackground(OrbitPalette.panel)
                }
                ForEach(tutorial["chapters"].arrayValue.indices, id: \.self) { index in
                    let chapter = tutorial["chapters"].arrayValue[index]
                    Section(chapter["title"].stringValue ?? "Objectives") {
                        ForEach(chapter["objectives"].arrayValue.indices, id: \.self) { j in
                            let objective = chapter["objectives"].arrayValue[j]
                            Label(objective["explanation"].stringValue ?? "Objective", systemImage: objective["completed"] == true ? "checkmark.circle" : "circle")
                        }
                    }.listRowBackground(OrbitPalette.panel)
                }
                if site == nil && tutorial["chapters"].arrayValue.isEmpty { Text("This opportunity has ended.").listRowBackground(OrbitPalette.panel) }
            } else if failed { Button("Retry briefing") { attempt += 1 }.listRowBackground(OrbitPalette.panel) }
            else { ProgressView("Loading briefing").listRowBackground(OrbitPalette.panel) }
        }
        .fleetList().navigationTitle("Briefing").navigationBarTitleDisplayMode(.inline)
        .task(id: attempt) {
            failed = false
            do {
                let response = try await game.query("world", fields: ["type":"Tutorial"])
                try Task.checkCancellation()
                tutorial = response["data"]
            } catch { if !Task.isCancelled { failed = true; game.report(error, operation: "Open report site briefing") } }
        }
    }
}
