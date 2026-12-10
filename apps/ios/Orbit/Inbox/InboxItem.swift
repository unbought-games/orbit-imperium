import Foundation

enum InboxFolder: String, CaseIterable, Identifiable {
    case inbox = "All mail", conversations = "Direct messages", reports = "Reports", alliance = "Alliance", archived = "Archived"
    case friends = "Friends", requests = "Requests", blocks = "Blocked players"
    var id: Self { self }
    var contacts: Bool { [.friends, .requests, .blocks].contains(self) }
    var symbol: String {
        switch self {
        case .inbox: "tray"
        case .conversations: "bubble.left.and.bubble.right"
        case .reports: "doc.text"
        case .alliance: "megaphone"
        case .archived: "archivebox"
        case .friends: "person.2"
        case .requests: "person.badge.plus"
        case .blocks: "hand.raised"
        }
    }
}

enum InboxSort: String, CaseIterable {
    case newest, oldest, total, fleet, defenses
    var label: String {
        switch self {
        case .newest: "Newest first"
        case .oldest: "Oldest first"
        case .total: "Most resources"
        case .fleet: "Fleet score"
        case .defenses: "Defense score"
        }
    }
}

enum InboxOperation { case read, archive, restore }
enum InboxKind: String { case conversation, circular, application, report }

extension JSONValue {
    func mailText(_ key: String) -> String { self[key].stringValue ?? "" }
}

struct InboxItem: Identifiable {
    let kind: InboxKind
    let sourceID: String
    let message: String
    let title: String
    let subtitle: String
    let label: String
    let timestamp: Int
    let unread: Bool
    let source: JSONValue
    var id: String { "\(kind.rawValue)/\(sourceID)/\(message)" }
    var date: Date { Date(timeIntervalSince1970: Double(timestamp) / 1_000) }
    var starred: Bool { kind == .report && source["starred"] == true }
    var archivable: Bool { kind != .application && (!starred || source["hidden"] == true) }
    var folder: InboxFolder {
        switch kind {
        case .conversation: .conversations
        case .report: .reports
        case .circular, .application: .alliance
        }
    }

    init?(_ kind: InboxKind, _ source: JSONValue, viewer: String, names: [String: String] = [:]) {
        self.kind = kind
        self.source = source
        let contact = source["contact"], latest = source["latest"]
        sourceID = kind == .conversation ? contact.mailText("player") : source.mailText("id")
        message = kind == .conversation ? latest.mailText("id") : ""
        guard !sourceID.isEmpty, kind != .conversation || !message.isEmpty else { return nil }
        switch kind {
        case .conversation:
            title = contact.mailText("username")
            label = "Direct message"
            subtitle = (latest.mailText("sender") == viewer ? "You: " : "") + latest.mailText("body")
            timestamp = latest["sent_at"].intValue ?? 0
            unread = source["unread"] == true
        case .circular:
            title = source.mailText("alliance_name")
            label = "Alliance circular"
            subtitle = source.mailText("sender_name") + " · " + source.mailText("body")
            timestamp = source["sent_at"].intValue ?? 0
            unread = source["read"] == false
        case .application:
            title = source.mailText("username")
            label = "Alliance application"
            subtitle = "Applied to join your alliance"
            timestamp = source["created_at"].intValue ?? 0
            unread = source["read"] == false
        case .report:
            let preview = InboxReportPreview(header: source, viewer: viewer, names: names)
            title = preview.title
            label = preview.label
            subtitle = preview.subtitle
            timestamp = source["observed_at"].intValue ?? 0
            unread = source["read"] == false
        }
    }

    var readTarget: JSONValue {
        switch kind {
        case .report: ["type": "ReadReport", "report": .string(sourceID)]
        case .conversation: ["type": "Read", "player": .string(sourceID), "message": .string(message)]
        case .circular: ["type": "ReadCircular", "circular": .string(sourceID)]
        case .application: ["type": "ReadApplication", "application": .string(sourceID)]
        }
    }

    static func batches(for operation: InboxOperation, items: [InboxItem]) -> [[InboxItem]] {
        let reading = operation == .read
        let eligible = items.filter { reading ? $0.unread : $0.archivable }
        // Report-only foreground commands have a smaller envelope.
        let reportOnly = eligible.allSatisfy { $0.kind == .report }
        let size = reading ? 10_000 : reportOnly ? 250 : 500
        return stride(from: 0, to: eligible.count, by: size).map {
            Array(eligible[$0..<min($0 + size, eligible.count)])
        }
    }

    var moveTarget: JSONValue? {
        switch kind {
        case .report: ["type":"Report", "report":.string(sourceID)]
        case .conversation: ["type":"Conversation", "player":.string(sourceID), "message":.string(message)]
        case .circular: ["type":"Circular", "circular":.string(sourceID)]
        case .application: nil
        }
    }

    func metric(_ sort: InboxSort) -> String? {
        guard kind == .report else { return nil }
        switch sort {
        case .total:
            let resources = source["preview"]["resources"]
            guard resources["visibility"] == "Known" else { return nil }
            return ReportInteger.total(["metal", "crystal", "deuterium"].map { resources["value"][$0].stringValue })
        case .fleet, .defenses:
            return ReportInteger.combine("0", source[sort == .fleet ? "fleet_investment" : "defense_investment"].stringValue)
        default: return nil
        }
    }

    static func ordered(_ rows: [InboxItem], sort: InboxSort) -> [InboxItem] {
        rows.sorted { a, b in
            if sort != .newest && sort != .oldest {
                let x = a.metric(sort), y = b.metric(sort)
                if let x, let y, x != y { return x.count == y.count ? x > y : x.count > y.count }
                if (x == nil) != (y == nil) { return x != nil }
            }
            if a.timestamp != b.timestamp { return sort == .oldest ? a.timestamp < b.timestamp : a.timestamp > b.timestamp }
            if a.kind == .report && b.kind == .report { return a.sourceID > b.sourceID }
            return a.id < b.id
        }
    }
}

struct InboxReportPreview {
    static let kinds = ["Phalanx", "Combat", "SiteEncounter", "Espionage", "Returned", "Delivered", "Harvested",
                        "Deployed", "Recalled", "SpyContact", "ContactLost", "MissionFailed", "Colonized",
                        "ColonizationFailed", "MissileImpact", "PlanetAbandoned", "MoonCreated", "MoonDestroyed",
                        "MoonFleetRedirected", "MoonTargetLost", "DevelopmentQueueCleared"]
    static func kindLabel(_ kind: String) -> String {
        if kind == "SiteEncounter" { return "NPC encounter" }
        if kind == "Returned" { return "Fleet returned" }
        return kind.replacingOccurrences(of: "([a-z])([A-Z])", with: "$1 $2", options: .regularExpression)
    }
    let title: String
    let label: String
    let subtitle: String

    init(header: JSONValue, viewer: String, names: [String: String]) {
        let kind = header.mailText("kind"), p = header["preview"], target = p["target"]
        label = Self.kindLabel(kind)
        let name = target["name"].stringValue ?? p.mailText("target_name")
        let homeward = kind == "Returned" || kind == "Recalled"
        let coordinates = homeward ? Self.coordinates(p["origin_coordinates"]) :
            [target["coordinates"], target, p["coordinates"], p["destination_coordinates"]].compactMap(Self.coordinates).first
        let bodyKind = homeward ? p["origin_kind"] : (target["kind"] != .null ? target["kind"] : p["target_kind"])
        let owner = names[target.mailText("owner")] ?? names[p.mailText("sender")]
        var details = [owner, bodyKind == "Moon" ? "Moon" : nil, coordinates].compactMap { $0 }
        if p == .null {
            title = label + " report"; subtitle = ""; return
        }
        switch kind {
        case "Espionage":
            title = name.isEmpty ? "Espionage scan" : "Scouted \(name)"
            if p != .null {
                for (key, unit, noun) in [("fleet", "Ship", "ships"), ("defenses", "Defense", "defenses")] {
                    let field = p[key]
                    if field["visibility"] == "Known" {
                        let count = field["value"].arrayValue.filter { $0["item"]["kind"] == .string(unit) }
                            .map { $0["count"].stringValue }
                        if let total = ReportInteger.total(count) { details.append("\(total) \(noun)") }
                    } else { details.append("\(noun.capitalized) unknown") }
                }
                if p["resources"]["visibility"] != "Known" { details.append("Resources unknown") }
            }
        case "Combat":
            let sides = Set(p["participants"].arrayValue.filter { $0.mailText("owner") == viewer }.map { $0.mailText("side") })
            let side = sides.count == 1 ? sides.first : nil
            let role = side == "Attacker" ? "Attack" : side == "Defender" ? "Defense" : "Battle"
            title = name.isEmpty ? "\(role) report" : "\(role) at \(name)"
            let outcome = p.mailText("outcome")
            if !outcome.isEmpty {
                let result = outcome == "MutualDestruction" ? "Mutual destruction" : outcome == "Draw" ? "Draw" :
                    side.map { outcome == $0 + "Victory" ? "Victory" : "Defeat" } ?? Self.kindLabel(outcome)
                details.insert(result, at: 0)
            }
        case "SpyContact": title = Self.coordinates(p["origin"]).map { "Probed from \($0)" } ?? "Espionage contact"
        case "Delivered":
            title = "Cargo delivered"
            if !name.isEmpty { details.insert("To " + name, at: 0) }
        case "Returned":
            title = "Fleet returned"
            details = [Self.endpoint("Home", p["origin_coordinates"], p["origin_kind"]),
                       Self.endpoint("Mission target", p["destination_coordinates"], p["target_kind"])].compactMap { $0 }
        case "Recalled":
            title = "Fleet recalled"
            details = [Self.endpoint("Homeward to", p["origin_coordinates"], p["origin_kind"])].compactMap { $0 }
        case "ContactLost": title = "Fleet contact lost"
        case "Deployed": title = "Fleet deployed"
        case "Harvested":
            let harvested = p["harvested"]
            title = harvested == .null ? "Harvest complete" : ReportObservation.positive(harvested) ? "Harvested" : "No debris collected"
        case "Colonized": title = "Colony founded"
        case "Phalanx": title = "Phalanx scan completed"
        case "ColonizationFailed":
            title = "Colony failed"
            let reasons = ["Occupied": "Position occupied", "PositionLocked": "Position locked", "ColonyCapacity": "Planet limit reached"]
            if let reason = reasons[p.mailText("reason")] { details.insert(reason, at: 0) }
        case "MoonCreated": title = "Moon formed"
        case "MoonFleetRedirected": title = "Fleet redirected to parent"
        case "DevelopmentQueueCleared":
            title = "Development queue cleared"
            details.append("\(ReportObservation.name(p["item"]["id"])) · Level \(ReportObservation.count(p["target_level"]))")
        case "MoonTargetLost": title = "Fleet target lost"
        case "SiteEncounter":
            let outcome = p.mailText("outcome")
            title = ["AttackerVictory": "Victory at NPC site", "DefenderVictory": "Defeat at NPC site",
                     "Draw": "Draw at NPC site", "MutualDestruction": "Defeat at NPC site"][outcome] ?? "NPC encounter"
        case "MissileImpact":
            let penetrating = Decimal(string: p.mailText("penetrating")) ?? 0
            if p["outcome"] == "NoTarget" { title = "Missile target unavailable" }
            else if penetrating > 0 { title = "\(penetrating) missile\(penetrating == 1 ? "" : "s") penetrated" }
            else if p["sent"] != .null && p["sent"] != "0" && p["sent"] == p["intercepted"] { title = "All missiles intercepted" }
            else { title = "Missile impact" }
        default: title = label
        }
        subtitle = details.joined(separator: " · ")
    }

    private static func endpoint(_ prefix: String, _ location: JSONValue, _ kind: JSONValue) -> String? {
        guard let coords = coordinates(location) else { return nil }
        return [prefix, kind == "Moon" ? "moon" : nil, coords].compactMap { $0 }.joined(separator: " ")
    }

    static func coordinates(_ c: JSONValue) -> String? {
        guard let g = c["galaxy"].intValue, let s = c["system"].intValue, let p = c["position"].intValue else { return nil }
        return "\(g):\(s):\(p)"
    }

}

extension InboxItem {
    func hasOutboundFleet(in overview: JSONValue, now: Date) -> Bool {
        let preview = source["preview"], target = preview["target"]
        guard preview["kind"] == "Espionage", target["body"] != .null else { return false }
        return overview["missions"]["fleets"].arrayValue.contains { fleet in
            let destination = fleet["intent"]["destination"]
            return fleet["leg"] == "Outbound" && (fleet["due_at"].intValue ?? 0) > Int(now.timeIntervalSince1970 * 1000) &&
                destination["type"] == "Body" && destination["id"] == target["body"] &&
                destination["expected_kind"] == target["kind"] && destination["expected_owner"] == target["owner"]
        }
    }
}

struct InboxGalaxyTarget: Hashable {
    let address: FleetAddress
    let kind: FleetTarget.Kind

    init?(_ header: JSONValue) {
        let p = header["preview"], type = p.mailText("kind"), target = p["target"]
        guard type != "SiteEncounter" else { return nil }
        let homeward = type == "Returned" || type == "Recalled"
        let c = homeward ? p["origin_coordinates"] :
            [target["coordinates"], target, p["coordinates"], p["destination_coordinates"]].first { FleetAddress($0) != nil } ?? .null
        guard let address = FleetAddress(c) else { return nil }
        self.address = address
        let bodyKind = homeward ? p["origin_kind"] : target["kind"] != .null ? target["kind"] : p["target_kind"]
        kind = type == "Harvested" ? .debris : type.hasPrefix("Moon") || bodyKind == "Moon" ? .moon : .planet
    }
}
