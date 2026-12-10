import SwiftUI

private final class EmpireBriefingObservation: ObservableObject {
    @Published var data: JSONValue?
    @Published var failure: OrbitFailure?
    @Published var retry = 0
    @Published var acknowledged: Set<String> = []

    private var scope = ""
    var events: Set<String> {
        guard let data, data["enrolled"] == true else { return [] }
        var events = Set(data["chapters"].arrayValue.flatMap { $0["objectives"].arrayValue }
            .filter { $0["completed"] == true }.compactMap { $0["id"].stringValue })
        if data["completed"] != true { events.insert("welcome") }
        return events
    }

    func install(_ tutorial: JSONValue, player: PlayerBinding) {
        let key = "briefing.\(player.universe).\(player.player).\(player.epoch).\(tutorial["program"].stringValue ?? "").\(tutorial["version"].intValue ?? 0)"
        if scope != key {
            scope = key
            acknowledged = Set(UserDefaults.standard.stringArray(forKey: key) ?? [])
        }
        data = tutorial
        failure = nil
    }

    func acknowledge(_ tutorial: JSONValue, player: PlayerBinding?) {
        guard let player else { return }
        install(tutorial, player: player)
        acknowledged.formUnion(events)
        UserDefaults.standard.set(acknowledged.sorted(), forKey: scope)
    }
}

struct EmpireBriefingSource: ViewModifier {
    @EnvironmentObject private var game: GameStore
    @StateObject private var observation = EmpireBriefingObservation()
    func body(content: Content) -> some View {
        content.environmentObject(observation)
            .task(id: "\(game.player?.player ?? "")/\(game.revision)/\(observation.retry)") {
                guard game.overview["protocol"] == 4, let player = game.player else { return }
                do {
                    let reply = try await game.query("world", fields: ["type": "Tutorial"])
                    try Task.checkCancellation()
                    guard reply["data"]["enrolled"].boolValue != nil else {
                        throw OrbitFailure.invalid("ios.empire.briefing.data", "Tutorial response lacks enrollment")
                    }
                    observation.install(reply["data"], player: player)
                } catch {
                    if !Task.isCancelled { observation.failure = .describe(error, operation: "Read empire briefing progress") }
                }
            }
    }
}

struct EmpireBriefingLink: View {
    @EnvironmentObject private var game: GameStore
    @EnvironmentObject private var observation: EmpireBriefingObservation

    var body: some View {
        if game.overview["protocol"] == 4, observation.data?["enrolled"] != false {
            NavigationLink {
                EmpireBriefing { observation.acknowledge($0, player: game.player) }
            } label: {
                ZStack(alignment: .topTrailing) {
                    Image(systemName: "book")
                    if !observation.events.isSubset(of: observation.acknowledged) {
                        Circle().fill(OrbitPalette.gold).frame(width: 6, height: 6).offset(x: 3, y: -2)
                    }
                }.frame(width: 44, height: 44)
            }
            .accessibilityLabel(observation.events.isSubset(of: observation.acknowledged) ? "Open briefing" : "Open briefing, unread updates")
        }
    }
}

struct EmpireBriefingSummary: View {
    @EnvironmentObject private var game: GameStore
    @EnvironmentObject private var observation: EmpireBriefingObservation
    @State private var details: OrbitFailure?

    var body: some View {
        if game.overview["protocol"] == 4 {
            if let tutorial = observation.data, tutorial["enrolled"] == true, tutorial["beginner"] == true, tutorial["completed"] != true {
                let objectives = tutorial["chapters"].arrayValue.flatMap { $0["objectives"].arrayValue }
                let remaining = objectives.filter { $0["completed"] != true }
                if let next = BriefingObjective.recommended(in: tutorial, overview: game.overview) ?? remaining.first {
                    let complete = objectives.count - remaining.count
                    NavigationLink {
                        EmpireBriefing { observation.acknowledge($0, player: game.player) }
                    } label: {
                        HStack(alignment: .center, spacing: 12) {
                            Image(systemName: "book").foregroundStyle(OrbitPalette.gold)
                            VStack(alignment: .leading, spacing: 4) {
                                if complete == 0 {
                                    Text("Your next step is in your briefing.").font(.headline)
                                    Text("Read your briefing").font(.subheadline).foregroundStyle(OrbitPalette.ice)
                                } else {
                                    Text("Step \(complete + 1) of \(objectives.count) · \(BriefingObjective.title(next))").font(.headline)
                                    Text("\(remaining.count) \(remaining.count == 1 ? "step" : "steps") remaining")
                                        .font(.subheadline).foregroundStyle(OrbitPalette.muted)
                                }
                            }
                            Spacer(minLength: 0)
                            Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(OrbitPalette.ice)
                        }
                        .frame(minHeight: 44)
                        .developPanel().contentShape(Rectangle())
                    }
                    .buttonStyle(.plain).accessibilityIdentifier("empire-briefing-summary")
                    .accessibilityHint("Opens your briefing")
                }
            } else if observation.data == nil {
                VStack(alignment: .leading, spacing: 4) {
                    if let failure = observation.failure {
                        Text("Briefing is unavailable. Try again.")
                        HStack {
                            Button("Retry") { observation.retry += 1 }.frame(minHeight: 44)
                            Button("Details") { details = failure }.frame(minHeight: 44)
                            NavigationLink("Open briefing") { EmpireBriefing { observation.acknowledge($0, player: game.player) } }
                        }
                    } else { ProgressView("Receiving your briefing") }
                }
                .sheet(item: $details) { OrbitFailureDetails(issue: $0) }
            }
        }
    }
}

private struct EmpireBriefing: View {
    @EnvironmentObject private var game: GameStore
    let opened: (JSONValue) -> Void
    @State private var tutorial: JSONValue?
    @State private var failed = false
    @State private var attempt = 0
    @State private var leavingBeginner = false
    @State private var selectedObjective: JSONValue?
    @State private var presented = false

    var body: some View {
        List {
            if failed {
                Button("Retry briefing") { attempt += 1 }.listRowBackground(OrbitPalette.panel)
            }
            if let tutorial, tutorial["enrolled"] == true {
                let chapters = tutorial["chapters"].arrayValue
                if let next = BriefingObjective.recommended(in: tutorial, overview: game.overview) {
                    Section("Next objective") { objectiveButton(next, recommended: true) }
                        .listRowBackground(OrbitPalette.panel)
                } else if tutorial["completed"] == true {
                    Label("Opening complete", systemImage: "checkmark.seal").listRowBackground(OrbitPalette.panel)
                }
                ForEach(chapters, id: \.briefingID) { chapter in
                    Section(chapter.allianceText("title")) {
                        ForEach(chapter["objectives"].arrayValue, id: \.briefingID) { objective in
                            objectiveButton(objective, recommended: false)
                        }
                    }.listRowBackground(OrbitPalette.panel)
                }
                if tutorial["beginner"] == true && tutorial["completed"] != true {
                    Button("Enter full experience") { leavingBeginner = true }
                        .listRowBackground(OrbitPalette.panel)
                        .disabled(game.isSubmitting || game.pendingCommand)
                        .confirmationDialog("Leave beginner mode?", isPresented: $leavingBeginner, titleVisibility: .visible) {
                            Button("Enter full experience") { Task { await submit(["type": "SetTutorialPresentation", "beginner": false]) } }
                        } message: { Text("You can keep following your briefing and earning its rewards.") }
                }
            } else if tutorial != nil {
                Text("Your empire has no opening briefing.").listRowBackground(OrbitPalette.panel)
            } else if !failed {
                ProgressView("Receiving your briefing").listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList().navigationTitle("Briefing").navigationBarTitleDisplayMode(.inline)
        .task(id: "\(attempt)/\(game.revision)") {
            do {
                let result = try await game.query("world", fields: ["type": "Tutorial"])
                try Task.checkCancellation()
                guard result["data"]["enrolled"].boolValue != nil else { throw OrbitFailure.invalid("ios.empire.briefing.data", "Tutorial response lacks enrollment") }
                tutorial = result["data"]; failed = false; opened(result["data"])
            } catch { if !Task.isCancelled { failed = true; game.report(error, operation: "Read empire briefing") } }
        }
        .navigationDestination(isPresented: $presented) {
            if let objective = selectedObjective, let tutorial {
                BriefingObjective(objective: objective, tutorial: tutorial)
            }
        }
    }

    private func objectiveButton(_ objective: JSONValue, recommended: Bool) -> some View {
        Button {
            selectedObjective = objective
            presented = true
        } label: {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Image(systemName: objective["completed"] == true ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(objective["completed"] == true ? OrbitPalette.gold : OrbitPalette.muted)
                VStack(alignment: .leading, spacing: 4) {
                    Text(BriefingObjective.title(objective)).font(recommended ? .headline : .body)
                    if recommended { Text(objective.allianceText("explanation")).font(.subheadline).foregroundStyle(.secondary) }
                }
                Spacer()
                Image(systemName: "chevron.right").font(.caption).foregroundStyle(.secondary)
            }.frame(minHeight: 44)
        }.foregroundStyle(.primary)
        .accessibilityValue(objective["completed"] == true ? "Accomplished" : "In progress")
    }

    private func submit(_ action: JSONValue) async {
        do { _ = try await game.submit(command: ["type": "World", "action": action]); attempt += 1 }
        catch { game.report(error, operation: "Change beginner presentation") }
    }
}

private struct BriefingObjective: View {
    @EnvironmentObject private var game: GameStore
    let objective: JSONValue
    let tutorial: JSONValue
    @State private var data: JSONValue?
    @State private var settingsReviewed = false
    private var current: JSONValue {
        (data ?? tutorial)["chapters"].arrayValue.flatMap { $0["objectives"].arrayValue }.first { $0["id"] == objective["id"] } ?? objective
    }
    private var action: JSONValue { current["next_action"] }
    private var home: String? { tutorial["homeworld"].stringValue }
    private static let items = ["metal": "MetalMine", "crystal": "CrystalMine", "deuterium": "DeuteriumSynthesizer",
                                "solar": "SolarPlant", "robotics": "RoboticsFactory", "lab": "ResearchLab", "shipyard": "Shipyard",
                                "energy": "EnergyTechnology", "combustion": "CombustionDrive", "fighter": "LightFighter",
                                "cargo": "SmallCargo", "reinvest": "MetalMine"]
    private static func item(_ objective: JSONValue) -> String? {
        let request = objective["next_action"]["request"]
        return request["building"].stringValue ?? request["research"].stringValue ?? request["item"]["id"].stringValue ??
            items[String(objective.briefingID.split(separator: "-").first ?? "")]
    }
    static func recommended(in tutorial: JSONValue, overview: JSONValue) -> JSONValue? {
        let all = tutorial["chapters"].arrayValue.flatMap { $0["objectives"].arrayValue }
        let ordered = tutorial["recommended_objectives"].arrayValue.compactMap { id in
            all.first { $0["id"] == id && $0["completed"] != true }
        }
        let home = overview["bodies"].arrayValue.first { $0["id"] == tutorial["homeworld"] }
        return ordered.first { objective in
            if let after = objective["after_objective"].stringValue, !all.contains(where: { $0.briefingID == after && $0["completed"] == true }) { return false }
            let action = objective["next_action"]
            switch action["type"] {
            case "ReviewProductionSettings": return (home?["levels"]["SolarPlant"].intValue ?? 0) >= 2
            case "Progression": return objective["inspection"]["terms"] != .null && objective["inspection"]["blockers"].arrayValue.isEmpty
            case "Attack":
                let site = tutorial["sites"].arrayValue.first { $0["site"]["destination"]["selection"]["id"] == action["site"]["id"] }
                let ships = home?["inventories"].arrayValue.filter { $0["item"]["kind"] == "Ship" && (Decimal(string: $0.allianceText("count")) ?? 0) > 0 } ?? []
                return site != nil && site?["busy"] != true && site?["site"]["retired"] != true &&
                    action["ships"].arrayValue.allSatisfy { id in ships.contains { $0["item"]["id"] == id } }
            default: return false
            }
        } ?? ordered.first
    }
    static func title(_ objective: JSONValue) -> String {
        switch objective.briefingID {
        case "production-settings": return "Review resource settings"
        case "contact": return "Make first contact"
        case "loaded": return "Collect raid loot"
        case "haul": return "Bring raid loot home"
        case "reinvest": return "Reinvest in your Metal Mine"
        case "fighter": return "Build a Light Fighter"
        case "cargo": return "Build a Small Cargo"
        default:
            guard let item = item(objective) else { return DevelopFormat.label(objective.briefingID) }
            let label = DevelopFormat.label(item)
            guard let level = objective["minimum_level"].intValue else { return label }
            if ["EnergyTechnology", "CombustionDrive"].contains(item) { return "Research \(label) level \(level)" }
            return level == 1 ? "Build \(label) level 1" : "Upgrade \(label) to level \(level)"
        }
    }
    var body: some View {
        DevelopPage(title: Self.title(current)) {
            Text(current.allianceText("explanation"))
            if current["completed"] == true { Label("Accomplished", systemImage: "checkmark.circle.fill").foregroundStyle(OrbitPalette.gold) }
            let rewards = DevelopFormat.resources.filter { (Decimal(string: current["reward"][$0].stringValue ?? "") ?? 0) > 0 }
            if !rewards.isEmpty {
                DevelopSection(title: "Reward") {
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 12) { rewardRows(rewards) }
                        VStack(alignment: .leading) { rewardRows(rewards) }
                    }
                }
            }
            destination
        }
        .task(id: game.revision) {
            if let response = try? await game.query("world", fields: ["type": "Tutorial"]), !Task.isCancelled { data = response["data"] }
        }
    }
    private func rewardRows(_ resources: [String]) -> some View {
        ForEach(resources, id: \.self) { resource in
            ResourceAmount(resource: resource, amount: DevelopFormat.amount(current["reward"][resource].stringValue))
        }
    }
    @ViewBuilder private var destination: some View {
        if let id = Self.item(current) {
            let area: DevelopmentArea = DevelopmentArea.resourceOrder.contains(id) ? .resources :
                ["LightFighter", "SmallCargo"].contains(id) ? .shipyard :
                ["EnergyTechnology", "CombustionDrive"].contains(id) ? .research : .facilities
            NavigationLink("Open \(DevelopFormat.label(id))") {
                DevelopmentOrder(area: area, itemID: id, shipyardBackTitle: Self.title(current))
                    .onAppear { selectHome() }
            }
        } else if current.briefingID == "production-settings" {
            NavigationLink("Open resource settings") {
                ProductionSettingsScreen().onAppear { selectHome(); settingsReviewed = true }
            }
            if current["completed"] != true && settingsReviewed {
                let ready = game.bodies.first { $0["id"].stringValue == home }?["levels"]["SolarPlant"].intValue ?? 0
                if ready < 2 { Text("Upgrade your Solar Plant to level 2 to complete this directive.").foregroundStyle(.secondary) }
                Button("Understood") { submit(["type": "ReviewProductionSettings"]) }
                    .disabled(ready < 2 || game.isSubmitting || game.pendingCommand)
            }
        } else if current.briefingID == "haul" {
            NavigationLink("Follow your fleet") { FleetsScreen() }
        } else if current["completed"] == true {
            NavigationLink("Open reports") { InboxScreen() }
        } else if action["type"] == "Attack" {
            let site = (data ?? tutorial)["sites"].arrayValue.first {
                $0["site"]["destination"]["selection"]["id"] == action["site"]["id"]
            }
            if let site {
                Text(site.allianceText("briefing"))
                NavigationLink("View outpost in Galaxy") { GalaxyScreen(coordinates: site["site"]["destination"]["coordinates"], kind: .site).onAppear { selectHome() } }
            } else if tutorial["beginner"] == true {
                Button("Prepare introductory operation") { submit(["type": "OpenTutorial"]) }
                    .disabled(game.pendingCommand || game.isSubmitting)
            } else { NavigationLink("Choose a target") { GalaxyScreen().onAppear { selectHome() } } }
            if let ship = action["ships"].arrayValue.first?.stringValue {
                NavigationLink("Build \(DevelopFormat.label(ship))") {
                    DevelopmentOrder(area: .shipyard, itemID: ship, shipyardBackTitle: Self.title(current)).onAppear { selectHome() }
                }
            }
        }
    }
    private func selectHome() { if let home { game.selectBody(home) } }
    private func submit(_ action: JSONValue) {
        Task {
            do { _ = try await game.submit(command: ["type": "World", "action": action]) }
            catch { game.report(error, operation: "Briefing · \(action.allianceText("type"))") }
        }
    }
}

private extension JSONValue {
    var briefingID: String { allianceText("id") }
}
