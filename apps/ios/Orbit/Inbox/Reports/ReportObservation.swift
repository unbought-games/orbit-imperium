import Foundation

/// Each fact is projected from the saved observation, independent of live colony state.
enum ReportFact {
    case combatLead(CombatReportLead)
    case note(String), value(String, String), resource(String, String), heading(String)
    case identity(String, name: String, id: String, alliance: JSONValue)
    case location(String, FleetAddress, FleetTarget.Kind)
    indirect case disclosure(String, [ReportFact])
}

struct ReportSection {
    let title: String
    let facts: [ReportFact]

    init(_ title: String, _ facts: [ReportFact]) {
        self.title = title
        self.facts = facts
    }
}

struct ReportObservation {
    let payload: JSONValue
    var viewer: String = ""
    var names: JSONValue = .null
    var alliances: JSONValue = .null
    var site: JSONValue = .null
    var ownedBodies: [JSONValue] = []
    var kind: String { payload["kind"].stringValue ?? "" }

    static func name(_ value: JSONValue, fallback: String = "Unknown") -> String {
        value.stringValue.map(DevelopFormat.label) ?? fallback
    }
    static func count(_ value: JSONValue, scale: Int = 0) -> String {
        let digits = value.stringValue ?? value.intValue.map(String.init)
        guard let digits, !digits.isEmpty, digits.utf8.allSatisfy({ (48...57).contains($0) }) else { return "Unknown" }
        let whole = digits.dropLast(min(scale, digits.count)).drop(while: { $0 == "0" })
        if whole.isEmpty { return "0" }
        let separator = Locale.current.groupingSeparator ?? ","
        var result = ""
        for (index, digit) in whole.enumerated() {
            if index > 0 && (whole.count - index).isMultiple(of: 3) { result += separator }
            result.append(digit)
        }
        return result
    }
    static func date(_ value: JSONValue) -> String {
        guard let ms = value.intValue else { return "Unknown" }
        return Date(timeIntervalSince1970: Double(ms) / 1000).formatted(date: .abbreviated, time: .standard)
    }
    static func percent(_ value: JSONValue) -> String {
        guard let ppm = value.intValue else { return "Unknown" }
        return (Double(ppm) / 1_000_000).formatted(.percent.precision(.fractionLength(0...4)))
    }
    static func positive(_ value: JSONValue) -> Bool {
        value.objectValue.values.contains { $0.stringValue?.contains(where: { $0 != "0" }) == true }
    }
    static func resources(_ value: JSONValue, debris: Bool = false) -> [ReportFact] {
        FleetOrders.resources.compactMap { key in
            if debris, key == "deuterium", value[key] == "0" || value[key] == .null { return nil }
            return .resource(key, count(value[key], scale: 6))
        }
    }
    static func units(_ value: JSONValue, empty: String = "None") -> [ReportFact] {
        let rows = value.arrayValue.map { row in
            ReportFact.value(name(row["item"]["id"] == .null ? row["ship_type"] : row["item"]["id"]), count(row["count"]))
        }
        return rows.isEmpty ? [.note(empty)] : rows
    }
    static func location(_ title: String, _ coordinates: JSONValue, _ kind: JSONValue = .null) -> [ReportFact] {
        guard let address = FleetAddress(coordinates) else { return [] }
        return [.location(title, address, FleetTarget.Kind(rawValue: kind.stringValue ?? "") ?? .planet)]
    }
    func player(_ value: JSONValue) -> String {
        guard let id = value.stringValue else { return "Unknown player" }
        if id.hasPrefix("participant-"), let number = Int(id.dropFirst("participant-".count)), number > 0 {
            return names[id].stringValue ?? "Participant \(number) (identity hidden)"
        }
        let name = id == viewer ? "You" : (names[id].stringValue ?? "Player " + id.prefix(8))
        if let tag = alliances[id]["tag"].stringValue { return "\(name) [\(tag)]" }
        return name
    }
    func identity(_ title: String, _ value: JSONValue) -> ReportFact {
        guard let id = value.stringValue else { return .value(title, "Unknown player") }
        guard UUID(uuidString: id) != nil else { return .value(title, player(value)) }
        return .identity(title, name: player(value), id: id, alliance: alliances[id])
    }
    var title: String {
        switch kind {
        case "Espionage": "Espionage report"
        case "SpyContact": "Spy contact"
        case "ContactLost": "Contact lost"
        case "Combat": "Combat report"
        case "Delivered": "Transport delivered"
        case "Returned": "Fleet returned"
        case "Recalled": "Fleet recalled"
        case "Deployed": "Fleet deployed"
        case "Harvested": "Debris harvested"
        case "Colonized": "Colony established"
        case "Phalanx": "Sensor phalanx"
        case "SiteEncounter": "NPC encounter"
        default: Self.name(payload["kind"], fallback: "Report")
        }
    }
    var sections: [ReportSection] {
        switch kind {
        case "Combat": return combatSections
        case "Espionage": return espionageSections
        case "SiteEncounter": return siteSections
        case "Phalanx": return phalanxSections
        case "DevelopmentQueueCleared":
            let item = Self.name(payload["item"]["id"])
            let level = Self.count(payload["target_level"])
            let host = ownedBodies.first(where: { $0["id"] == payload["body"] })
            let location = host.map { "\(ColonyLabel.name($0)) \(ColonyLabel.coordinates($0))" } ?? "Former colony"
            let reason: String
            switch payload["reason"] {
            case "InsufficientResources": reason = "The colony had too few resources. Supply the colony before ordering again."
            case "NoFreeField": reason = "The colony had no free fields. Make room before ordering again."
            case "LabLocked": reason = "The research lab was busy. Wait for the conflicting work to finish before ordering again."
            default: reason = "Review the current requirements in Develop before ordering again."
            }
            return [.init("\(item) level \(level) could not start", [.value("Location", location), .note(host == nil ? "This location is no longer in your empire. Choose an owned colony for a new order." : reason),
                          .value("Waiting orders cleared", Self.count(payload["cleared"])), .note("No resources were charged.")])]
        case "MoonDestroyed", "MoonTargetLost", "MoonFleetRedirected", "MoonCreated", "PlanetAbandoned": return colonyLossSections
        case "MissileImpact":
            let p = payload
            var facts = [identity("Attacker", p["attacker"])]
            facts += Self.location("Origin", p["origin"], p["origin_kind"]) + Self.location("Target", p["target"], p["target_kind"])
            if p["outcome"] == "NoTarget" {
                facts.append(.note("The target was gone at arrival. All interceptors and defenses remained intact."))
                return [.init("Target unavailable", facts)]
            }
            for (key, title) in [("sent","Sent"),("intercepted","Intercepted"),("penetrating","Penetrating"),("interceptors_remaining","Your interceptors remaining")] where p[key] != .null {
                facts.append(.value(title, Self.count(p[key])))
            }
            let losses = p["destroyed"].objectValue.sorted { $0.key < $1.key }.map { ReportFact.value(DevelopFormat.label($0.key), Self.count($0.value)) }
            return [.init("Impact", facts), .init("Permanently destroyed defenses", (losses.isEmpty ? [.note("No defenses destroyed.")] : losses) + [.note("Missile damage produces no debris or defense recovery.")])]
        case "SpyContact":
            let p = payload
            let facts = [identity("Probes sent by", p["sender"])] +
                Self.location("Origin " + Self.name(p["origin_kind"], fallback: "Planet").lowercased(), p["origin"], p["origin_kind"]) +
                Self.location("Target " + Self.name(p["target_kind"], fallback: "Planet").lowercased(), p["target"], p["target_kind"])
            return [.init("Probe contact", facts), .init("Counterespionage", detection(p) + [.note("Intelligence acquired by the observer is private.")])]
        case "ContactLost":
            return [.init("Your fleet was destroyed", Self.location("Target", payload["target"], payload["target_kind"]) +
                          [.note("Contact was lost in the first round. The defender’s outcome is unknown.")]),
                    .init("Your ships lost", Self.units(payload["own_lost_ships"])), .init("Your cargo lost", Self.resources(payload["own_cargo_loss"]))]
        case "Colonized", "ColonizationFailed": return colonizationSections
        case "Delivered", "Returned", "Recalled", "Harvested", "MissionFailed", "Deployed": return missionSections
        default: return [.init("Report unavailable", [.note("This app version cannot display this observation. Update the app to read it.")])]
        }
    }

    private var missionSections: [ReportSection] {
        let p = payload, delivered = kind == "Delivered", returning = ["Recalled","Returned"].contains(kind)
        let origin = delivered ? p["origin"] : p["origin_coordinates"]
        let dest = delivered ? p["target"] : p["destination_coordinates"]
        let targetKind = p["target_kind"] == .null ? p["destination"]["expected_kind"] : p["target_kind"]
        let originLabel = [returning ? "Returning to" : "From", p["origin_name"].stringValue].compactMap { $0 }.joined(separator: " · ")
        let targetLabel = [returning ? "From" : "To", p["target_name"].stringValue].compactMap { $0 }.joined(separator: " · ")
        let first = Self.location(originLabel, origin, p["origin_kind"])
        let second: [ReportFact] = p["destination"]["type"] == "Site" ? [.note((site["title"].stringValue ?? "Personal site") + " · private operation")] :
            Self.location(targetLabel, dest == .null ? p["target"] : dest, kind == "Harvested" ? "Debris" : targetKind)
        var rows = [ReportSection("Route", returning ? second + first : first + second)]
        if let reason = p["reason"].stringValue { rows.append(.init("Reason", [.note(DevelopFormat.label(reason))])) }
        if kind == "Harvested" {
            rows.append(.init("Harvested resources", p["harvested"] == .null ?
                              [.note("Harvested amount unavailable. This older report recorded only total carried resources, including cargo loaded before departure.")] : Self.resources(p["harvested"], debris: true)))
        }
        if p["cargo"] != .null && (kind != "Harvested" || p["harvested"] == .null) {
            rows.append(.init(["Delivered","Deployed","Returned"].contains(kind) ? "Delivered resources" : "Carried resources", Self.resources(p["cargo"])))
        }
        if kind == "Returned" && p["destination"]["type"] == "Site" {
            rows.append(.init("", [.note("This cargo reached the return destination. Directive rewards are credited separately.")]))
        }
        if p["ships"] != .null { rows.append(.init("Your ships", Self.units(p["ships"], empty: "No ships"))) }
        return rows.filter { !$0.facts.isEmpty }
    }
    private var colonizationSections: [ReportSection] {
        let p = payload
        var facts = Self.location("Destination", p["destination_coordinates"])
        var rows: [ReportSection] = []
        if kind == "Colonized" {
            facts += [.value("Fields", Self.count(p["fields"])), .value("Diameter", Self.count(p["diameter_km"]) + " km"),
                      .value("Temperature", "\(p["min_temperature"].intValue.map(String.init) ?? "Unknown") to \(p["max_temperature"].intValue.map(String.init) ?? "Unknown") °C"),
                      .note("One Colony Ship was consumed.")]
            rows.append(.init("New colony", facts))
            rows.append(.init("Resources at founding", Self.resources(p["resources"])))
        } else {
            let reason = ["Occupied":"The position was occupied at arrival.", "PositionLocked":"The position was locked at arrival.", "ColonyCapacity":"Your planet limit was full at arrival."]
            facts += [.note(reason[p["reason"].stringValue ?? ""] ?? "The fleet could not establish a colony."), .note("All ships and cargo return. The fuel was spent.")]
            rows.append(.init("Arrival", facts))
        }
        rows.append(.init("Return flight", [p["return_at"] == .null ? .note("No ships remain to return. The fleet slot was released.") : .value("Arrival", Self.date(p["return_at"]))]))
        return rows
    }
}
