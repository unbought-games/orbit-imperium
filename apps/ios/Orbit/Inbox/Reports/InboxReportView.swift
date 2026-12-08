import SwiftUI

struct InboxReportView: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    let reportID: String
    var onChange: () -> Void = {}
    @State private var detail: JSONValue = .null
    @State private var header: JSONValue = .null
    @State private var sections: [ReportSection] = []
    @State private var loading = true
    @State private var working = false
    @State private var queueDetails: OrbitFailure?
    @State private var failed = false
    @State private var confirmation: ReportConfirmation?
    @State private var sharing = false
    @State private var revision: UInt64 = 0
    @State private var generation = UUID()

    private var observation: ReportObservation {
        .init(payload: detail["payload"], viewer: game.player?.player ?? "", names: detail["player_names"], alliances: detail["player_alliances"], ownedBodies: game.bodies)
    }
    var body: some View {
        List {
            if detail == .null || header["id"].stringValue != reportID {
                if loading { ProgressView("Loading report").listRowBackground(OrbitPalette.panel) }
                else if failed { Button("Retry report") { Task { await load() } }.listRowBackground(OrbitPalette.panel) }
            } else {
                let combat = observation.kind == "Combat"
                if !combat {
                    Section { timestamp }.listRowBackground(OrbitPalette.panel)
                }
                ForEach(sections.indices, id: \.self) { i in
                    let section = sections[i]
                    Section {
                        if combat && section.facts.allSatisfy({ if case .resource = $0 { true } else { false } }) {
                            BattleResources(facts: section.facts)
                        } else {
                            ReportFactsView(facts: section.facts, reportID: reportID)
                        }
                    } header: {
                        if !(i == 0 && combat) && !section.title.isEmpty { Text(section.title) }
                    } footer: {
                        if combat && i == 0 { timestamp }
                    }.listRowBackground(OrbitPalette.panel)
                    if i == 0 {
                        ReportContextActions(payload: observation.payload, reportID: reportID,
                                             names: detail["player_names"], alliances: detail["player_alliances"])
                    }
                }
                if observation.kind == "DevelopmentQueueCleared" {
                    Button("Details") {
                        let p = observation.payload
                        queueDetails = OrbitFailure(site: "development.queue.start", message: "The queued order could not start.",
                            detail: "Order: \(p["item"]["id"].stringValue ?? "Unknown") / level \(p["target_level"].intValue ?? 0)\nBody: \(p["body"].stringValue ?? "Unknown")\nCondition: \(p["reason"].stringValue ?? "Unknown")\nWaiting orders cleared: \(p["cleared"].intValue ?? 0)")
                    }.listRowBackground(OrbitPalette.panel)
                }
                if failed {
                    Button("Refresh report") { Task { await load() } }.listRowBackground(OrbitPalette.panel)
                }
            }
        }
        .fleetList().navigationTitle(detail == .null ? "Report" : observation.title).navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if detail != .null && header["id"].stringValue == reportID {
                ToolbarItem(placement: .primaryAction) {
                    Menu {
                        let starred = header["starred"] == true, hidden = header["hidden"] == true
                        Button {
                            if starred && header["shared"] == true { confirmation = .unstar }
                            else { run(.star(!starred)) }
                        } label: { Label(starred ? "Unstar report" : "Star report", systemImage: starred ? "star.slash" : "star") }
                        if ["Combat","Espionage","ContactLost"].contains(observation.kind) {
                            Button { sharing = true } label: { Label("Share report", systemImage: "square.and.arrow.up") }
                        }
                        Button {
                            if !hidden && header["shared"] == true { confirmation = .archive }
                            else { run(hidden ? .restore : .archive(false)) }
                        } label: { Label(hidden ? "Move to inbox" : "Archive report", systemImage: hidden ? "tray" : "archivebox") }
                    } label: { Image(systemName: "ellipsis.circle") }
                    .accessibilityLabel("Report actions").disabled(working || loading || game.isSubmitting || game.pendingCommand)
                }
            }
        }
        .sheet(item: $queueDetails) { OrbitFailureDetails(issue: $0) }
        .alert(item: $confirmation) { action in
            switch action {
            case .archive: Alert(title: Text("Archive this shared report?"), message: Text("Its public link will stop working."),
                                primaryButton: .destructive(Text("Archive and stop sharing")) { run(.archive(true)) }, secondaryButton: .cancel())
            case .unstar: Alert(title: Text("Unstar this shared report?"), message: Text("Unstarring allows archiving from the inbox. Its public link stays active."),
                               primaryButton: .default(Text("Unstar report")) { run(.star(false)) }, secondaryButton: .cancel())
            }
        }
        .navigationDestination(isPresented: $sharing) {
            ReportSharingView(reportID: reportID) { newHeader, newRevision in
                if newRevision >= revision {
                    header = newHeader
                    revision = newRevision
                    onChange()
                }
            }
        }
        .refreshable { await load() }
        .task(id: reportID) { await load() }
    }

    private var timestamp: some View {
        HStack(spacing: 6) {
            Image(systemName: "clock").accessibilityHidden(true)
            Text(ReportObservation.date(header["observed_at"])).textSelection(.enabled)
            if header["starred"] == true { Image(systemName: "star.fill").foregroundStyle(OrbitPalette.gold).accessibilityLabel("Starred") }
        }.font(.footnote).foregroundStyle(OrbitPalette.muted)
    }

    private func load() async {
        guard !working, let player = game.player else { return }
        let request = UUID()
        generation = request
        if header["id"].stringValue != reportID { revision = 0; detail = .null; header = .null; sections = [] }
        loading = true
        defer { if generation == request { loading = false } }
        do {
            let data = try await game.read("reports/\(reportID)", headers: ["X-Orbit-Report-Preview":"1"])
            try Task.checkCancellation()
            let item = data["data"]
            guard item["header"]["id"].stringValue == reportID,
                  item["payload"]["kind"] == item["header"]["kind"], item["payload"]["kind"].stringValue != nil,
                  let seen = data["viewer_revision"].stringValue.flatMap(UInt64.init) else {
                throw OrbitFailure.invalid("ios.reports.detail", "Report \(reportID) returned mismatched header, kind or revision")
            }
            guard game.player == player, generation == request, seen >= revision else { return }
            revision = seen
            detail = item
            header = item["header"]
            sections = observation.sections
            failed = false
            if header["read"] == false {
                let marked = try await game.read("reports/read", fields: ["reports": .array([.string(reportID)])], headers: ["X-Orbit-Report-Preview":"1"])
                try Task.checkCancellation()
                guard let updated = marked["items"].arrayValue.first(where: { $0["id"].stringValue == reportID }), updated["read"] == true,
                      let seen = marked["viewer_revision"].stringValue.flatMap(UInt64.init) else {
                    throw OrbitFailure.invalid("ios.reports.markRead", "Displayed report \(reportID) lacked read acknowledgement")
                }
                guard generation == request else { return }
                if seen >= revision { header = updated; revision = seen }
                onChange()
                await game.refreshInboxBadge()
            }
            let p = item["payload"]
            let siteID = p["kind"] == "SiteEncounter" ? p["site"].stringValue : p["destination"]["selection"]["id"].stringValue
            // Historical reports remain readable after a personal site has retired.
            if let siteID, let tutorial = try? await game.query("world", fields: ["type":"Tutorial"]),
               !Task.isCancelled, generation == request, game.player == player,
               let site = tutorial["data"]["sites"].arrayValue.first(where: { $0["site"]["destination"]["selection"]["id"].stringValue == siteID }) {
                var enriched = observation
                enriched.site = site
                sections = enriched.sections
            }
        } catch {
            if !Task.isCancelled && game.player == player && generation == request {
                failed = true
                game.report(error, operation: detail == .null ? "Open report \(reportID)" : "Refresh report and acknowledge read \(reportID)")
            }
        }
    }

    private enum Mutation { case star(Bool), archive(Bool), restore }
    private enum ReportConfirmation: String, Identifiable { case unstar, archive; var id: Self { self } }

    private func run(_ mutation: Mutation) {
        guard !working, !loading else { return }
        working = true
        Task {
            var action: JSONValue
            var closes = false
            let id = JSONValue.string(reportID)
            switch mutation {
            case .star(let enabled): action = ["type":"SetReportStarred","report":id,"starred":.bool(enabled)]
            case .archive(let revoke): action = ["type":"ArchiveReport","report":id,"revoke_share":.bool(revoke)]; closes = true
            case .restore: action = ["type":"SetReportHidden","report":id,"hidden":false]; closes = true
            }
            do {
                _ = try await game.submit(command: ["type":"World","action":action])
                working = false
                onChange()
                if closes { dismiss(); await game.refreshInboxBadge() }
                else { await load() }
            } catch {
                working = false
                game.report(error, operation: "\(action["type"].stringValue ?? "Update") report \(reportID)")
            }
        }
    }
}

struct ReportFactsView: View {
    let facts: [ReportFact]
    let reportID: String?
    var body: some View {
        ForEach(facts.indices, id: \.self) { i in
            ReportFactRow(fact: facts[i], reportID: reportID)
        }
    }
}

private struct ReportFactRow: View {
    let fact: ReportFact
    let reportID: String?
    @State private var open = false

    var body: some View {
        switch fact {
        case .combatLead(let lead): CombatReportHeadline(lead: lead)
        case .note(let text): Text(text).font(.subheadline).foregroundStyle(OrbitPalette.muted).textSelection(.enabled)
        case .value(let label, let value):
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline, spacing: 14) {
                    Text(label).fixedSize()
                    Spacer(minLength: 0)
                    Text(value).foregroundStyle(OrbitPalette.muted).monospacedDigit().fixedSize()
                }
                VStack(alignment: .leading, spacing: 4) {
                    Text(label)
                    Text(value).font(.subheadline).monospacedDigit().foregroundStyle(OrbitPalette.muted)
                }
            }.accessibilityElement(children: .combine).textSelection(.enabled)
        case .resource(let kind, let amount):
            ViewThatFits(in: .horizontal) {
                HStack {
                    Text(kind.capitalized)
                    Spacer(minLength: 12)
                    ResourceAmount(resource: kind, amount: amount).fixedSize()
                }
                VStack(alignment: .leading) { Text(kind.capitalized); ResourceAmount(resource: kind, amount: amount) }
            }.textSelection(.enabled).accessibilityElement(children: .ignore).accessibilityLabel("\(kind.capitalized) \(amount)")
        case .heading(let title): Text(title).font(.headline).accessibilityAddTraits(.isHeader)
        case .identity(let title, let name, let id, let alliance):
            if let reportID {
                NavigationLink { ReportPlayerProfile(reportID: reportID, playerID: id, name: name, alliance: alliance) } label: {
                    LabeledContent(title) { Text(name).foregroundStyle(OrbitPalette.ice) }
                }.accessibilityHint("Opens the player profile")
            } else { LabeledContent(title, value: name) }
        case .location(let title, let at, let kind):
            if reportID != nil {
                NavigationLink { GalaxyScreen(coordinates: at.json, kind: kind) } label: {
                    LabeledContent(title) { Text(verbatim: at.display).monospacedDigit().foregroundStyle(OrbitPalette.ice) }
                }.accessibilityHint("Opens this position in Galaxy")
            } else { LabeledContent(title, value: at.display) }
        case .disclosure(let title, let facts):
            DisclosureGroup(isExpanded: $open) {
                if open { ReportFactsView(facts: facts, reportID: reportID) }
            } label: { Text(title) }
        }
    }
}
