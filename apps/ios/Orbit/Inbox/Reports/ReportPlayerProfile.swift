import SwiftUI

struct DossierName {
    let primary: String
    let username: String?

    init(display: JSONValue, fallback: String) {
        func nonempty(_ value: JSONValue) -> String? {
            guard let text = value.stringValue?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty else { return nil }
            return text
        }
        let custom = nonempty(display["identity"]["name"])
        let player = nonempty(display["username"])
        primary = custom ?? player ?? fallback
        username = (player == primary) ? nil : player
    }
}

struct ReportPlayerProfile: View {
    @EnvironmentObject private var game: GameStore
    var reportID: String? = nil
    let playerID: String
    let name: String
    let alliance: JSONValue
    var sourceOverride: JSONValue? = nil
    @State private var display: JSONValue?
    @State private var failed = false
    @State private var attempt = 0

    private var affiliation: JSONValue {
        if reportID != nil { return alliance }
        return display.map { $0["alliance"] } ?? alliance
    }
    private var source: JSONValue {
        if let sourceOverride { return sourceOverride }
        if let reportID { return ["type":"Report","report":.string(reportID)] }
        if game.player?.player == playerID { return ["type":"SelfAccount"] }
        return ["type":"Rankings","players":.array([.string(playerID)])]
    }
    private var title: String {
        let title = display?["title"] ?? .null
        if let expires = title["expires_at"].intValue, Double(expires) <= game.serverNow.timeIntervalSince1970 { return "Commander" }
        return title["label"].stringValue ?? "Commander"
    }

    var body: some View {
        let identity = DossierName(display: display ?? .null, fallback: name)
        List {
            Section {
                HStack(spacing: 12) {
                    if let appearance = display?["insignia"], appearance != .null {
                        // Profile insignias and composed alliance crests share the same installed appearance.
                        AllianceCrest(summary: ["visual_identity":["crest":["recipe":appearance["recipe"],"appearance":appearance]]], size: 46)
                    }
                    Text(identity.primary)
                        .font(.system(.title2, design: .serif, weight: .semibold))
                }
                WarPlayerMark(window: display?["war_with_viewer"] ?? .null)
                if let username = identity.username {
                    Text(username).foregroundStyle(.secondary)
                }
                if display?["kind"] == "bot" { Text("Automated empire") }
                else if let display, display != .null { Text(title) }
                if let tagline = display?["identity"]["tagline"].stringValue, !tagline.isEmpty { Text(tagline) }
                if display?["supporter_tier"].intValue != nil { Label("Orbit Imperium supporter", systemImage: "star") }
                if failed { Button("Retry public profile") { attempt += 1 } }
                else if display == nil { ProgressView("Loading public profile") }
            }.listRowBackground(OrbitPalette.panel)
            Section(reportID != nil ? "Recorded alliance" : "Alliance") {
                if let id = affiliation["id"].stringValue, let title = affiliation["name"].stringValue {
                    NavigationLink { AllianceScreen(allianceID: id) } label: {
                        HStack {
                            if affiliation["visual_identity"] != .null { AllianceCrest(summary: affiliation, size: 28) }
                            Text(title)
                        }
                    }
                } else { Text(reportID != nil ? "No alliance recorded." : "Independent empire").foregroundStyle(.secondary) }
            }.listRowBackground(OrbitPalette.panel)
            if reportID == nil, let marks = display?["marks"].arrayValue, !marks.isEmpty {
                Section("Contribution honors") {
                    ForEach(marks.indices, id: \.self) { index in
                        Label(marks[index]["name"].stringValue ?? "Earned honor", systemImage: "medal")
                    }
                }.listRowBackground(OrbitPalette.panel)
            }
            Section {
                if game.player?.player != playerID {
                    NavigationLink("Send message") { InboxConversationScreen(playerID: playerID) }
                }
                Link("Open public empire profile", destination: OrbitServer.origin.appending(path: "profiles/empire/\(playerID)"))
            }.listRowBackground(OrbitPalette.panel)
        }
        .fleetList().navigationTitle("Empire dossier").navigationBarTitleDisplayMode(.inline)
        .task(id: "\(attempt)-\(game.revision)-\(game.communityRevision)") {
            failed = false
            do {
                let data = try await game.read("player-profiles", fields: ["source":source],
                                               headers: ["X-Orbit-Insignia":"5","X-Orbit-Identity":"1","X-Orbit-Rewards":"1","X-Orbit-Alliance-Presentation":"1"])
                try Task.checkCancellation()
                display = data["players"].arrayValue.first { $0["player"].stringValue == playerID } ?? .null
            } catch { if !Task.isCancelled { failed = true; game.report(error, operation: "Load player profile \(playerID) from \(source["type"].stringValue ?? "profile")") } }
        }
    }
}
