import SwiftUI

private extension JSONValue {
    func warDate(_ field: String) -> Date {
        Date(timeIntervalSince1970: Double(self[field].intValue ?? 0) / 1000)
    }
}

struct WarPlayerMark: View {
    let window: JSONValue
    @EnvironmentObject private var game: GameStore
    var body: some View {
        if window != .null {
            TimelineView(.explicit(warRefreshDates([window], clock: game.serverNow))) { _ in
                let now = game.serverNow
                if window.warDate("starts_at") <= now && now < window.warDate("ends_at") {
                    Label("At war", systemImage: "flag.fill")
                        .font(.caption.weight(.semibold)).foregroundStyle(OrbitPalette.gold)
                }
            }
        }
    }
}

// TimelineView schedules against the device clock. The bounds come from the server.
private func warRefreshDates(_ wars: [JSONValue], clock: Date) -> [Date] {
    let deviceNow = Date()
    let future = wars.flatMap { war in ["starts_at", "ends_at", "truce_until"].map { war.warDate($0) } }
        .filter { $0 > clock }.map { deviceNow.addingTimeInterval($0.timeIntervalSince(clock)) }
    return [deviceNow] + future.sorted()
}

struct AllianceWarRows: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let wars: [JSONValue]
    var alliance: JSONValue = .null
    var manage = false
    @EnvironmentObject private var game: GameStore
    var body: some View {
        TimelineView(.explicit(warRefreshDates(wars, clock: game.serverNow))) { _ in
            let now = game.serverNow
            let visible = wars.filter { now < $0.warDate(alliance == .null ? "ends_at" : "truce_until") }
            VStack(alignment: .leading, spacing: 10) {
                if visible.isEmpty { Text("No current wars.").foregroundStyle(.secondary) }
                ForEach(visible, id: \.allianceRowID) { war in
                    if war != visible.first { Divider() }
                    AllianceWarRow(model: model, war: war, alliance: alliance, now: now, manage: manage)
                }
            }.frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

private struct AllianceWarRow: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let war: JSONValue
    let alliance: JSONValue
    let now: Date
    let manage: Bool
    @EnvironmentObject private var game: GameStore
    @State private var choice: WarAction?

    private var other: JSONValue { war["declarer"]["id"] == alliance ? war["opponent"] : war["declarer"] }
    private var participant: Bool {
        let mine = model.detail["summary"]["id"]
        return mine != .null && (war["declarer"]["id"] == mine || war["opponent"]["id"] == mine)
    }
    private func partyLink(_ party: JSONValue) -> some View {
        Group {
            if war["end_reason"] == "disbanded", war["ended_by"] == party["id"] {
                Text(party.allianceText("name"))
            } else {
                NavigationLink {
                    AlliancePublicPage(model: model, allianceID: party.allianceRowID)
                } label: {
                    Text(party.allianceText("name")).frame(minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.borderless)
            }
        }.font(.headline)
    }
    private var ended: Bool { now >= war.warDate("ends_at") }
    private var declared: Bool { !ended && now < war.warDate("starts_at") }
    private func date(_ field: String) -> String {
        war.warDate(field).formatted(date: .abbreviated, time: .shortened)
    }
    private var timing: String {
        if ended {
            let reason: String
            switch war.allianceText("end_reason") {
            case "peace": reason = "Peace accepted."
            case "surrender", "disbanded":
                let party = war["ended_by"] == war["declarer"]["id"] ? war["declarer"] : war["opponent"]
                reason = party.allianceText("name") + (war["end_reason"] == "surrender" ? " surrendered." : " disbanded.")
            default: reason = "War expired."
            }
            return "\(reason) Truce until \(date("truce_until"))."
        }
        if declared { return "Starts \(date("starts_at")). Ends \(date("ends_at"))." }
        return "Ends \(date("ends_at"))."
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            if alliance == .null {
                partyLink(war["declarer"])
                Text("vs.").font(.caption).foregroundStyle(.secondary)
                partyLink(war["opponent"])
            } else {
                partyLink(other)
            }
            Text(ended ? "Truce" : declared ? "Declared" : "At war").font(.subheadline.weight(.semibold)).foregroundStyle(OrbitPalette.gold)
            Text(timing).font(.subheadline).foregroundStyle(.secondary)
            if !ended, war["peace_offered_by"] != .null {
                let proposer = war["peace_offered_by"] == war["declarer"]["id"] ? war["declarer"] : war["opponent"]
                Text("\(proposer.allianceText("name")) offered peace.").font(.subheadline)
            }
            if manage && participant && !ended && model.can("ManageWars") {
                Menu {
                    if war["peace_offered_by"] == .null { Button(WarAction.offer.title) { choice = .offer } }
                    else if war["peace_offered_by"] != model.detail["summary"]["id"] {
                        Button(WarAction.accept.title) { choice = .accept }
                        Button(WarAction.decline.title) { choice = .decline }
                    }
                    Button(WarAction.surrender.title, role: .destructive) { choice = .surrender }
                } label: { Label("Manage war", systemImage: "chevron.up.chevron.down").frame(minHeight: 44) }.disabled(model.busy)
            }
        }.alert(choice?.title ?? "", isPresented: Binding(get: { choice != nil }, set: { if !$0 { choice = nil } }), presenting: choice) { action in
            Button("Cancel", role: .cancel) {}
            Button(action.title, role: action == .surrender ? .destructive : nil) {
                Task { _ = await model.adminCommand(action.rawValue, ["war":war["id"]], game: game) }
            }
        } message: { action in Text(action.message((war["declarer"]["id"] == model.detail["summary"]["id"] ? war["opponent"] : war["declarer"]).allianceText("name"))) }
    }
}

private enum WarAction: String {
    case offer = "OfferPeace", accept = "AcceptPeace", decline = "DeclinePeace", surrender = "SurrenderWar"
    var title: String {
        switch self {
        case .offer: "Offer peace"
        case .accept: "Accept peace"
        case .decline: "Decline peace"
        case .surrender: "Surrender"
        }
    }
    func message(_ opponent: String) -> String {
        switch self {
        case .offer: "The war continues until \(opponent) accepts your offer."
        case .accept: "Peace with \(opponent) takes effect immediately. A seven-day truce begins. Wartime attacks already in flight keep protection for up to 24 hours."
        case .decline: "The war with \(opponent) continues."
        case .surrender: "Your alliance will surrender to \(opponent) immediately. A seven-day truce begins. Wartime attacks already in flight keep protection for up to 24 hours."
        }
    }
}

struct UniverseWars: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @State private var wars: [JSONValue]?
    @State private var failed = false
    @State private var attempt = 0
    var body: some View {
        List {
            if let wars {
                AllianceWarRows(model: model, wars: wars).listRowBackground(OrbitPalette.panel)
            } else if failed {
                Button("Retry alliance wars") { attempt += 1 }
            } else { ProgressView("Loading wars") }
        }.allianceList("Universe wars")
            .task(id: "\(attempt)-\(game.communityRevision)-\(game.revision)") {
                repeat {
                    await load()
                    do { try await Task.sleep(for: .seconds(60)) } catch { return }
                } while !Task.isCancelled
            }
            .refreshable { await load() }
    }
    private func load() async {
        do {
            let result = try await AllianceAPI.query(["type":"Wars"], game: game)
            try Task.checkCancellation()
            wars = result["wars"].arrayValue
            failed = false
        } catch {
            guard !Task.isCancelled else { return }
            failed = true
            game.report(error, operation: "Load universe wars")
        }
    }
}
