import Foundation

struct EmpireEndpoint {
    let bodyID: String?
    let name: String
    let coordinates: JSONValue
    let kind: FleetTarget.Kind?

    init(view: JSONValue, id: JSONValue, at: JSONValue, kind: String?) {
        let bodies = view["bodies"].arrayValue + view["destinations"].arrayValue
        let body = id.stringValue.flatMap { key in bodies.first { $0["id"].stringValue == key } }
        self.bodyID = id.stringValue
        self.kind = (body?["kind"].stringValue ?? kind).flatMap(FleetTarget.Kind.init(rawValue:))
        coordinates = at == .null ? body?["coordinates"] ?? .null : at
        switch self.kind {
        case .site: name = "Personal site"
        case .debris: name = "Debris field"
        case .empty: name = "Empty position"
        default: name = body?["name"].stringValue ?? self.kind?.rawValue ?? "Unrevealed body"
        }
    }
}

struct EmpireMovement: Identifiable {
    enum Source { case own, incoming, missile }
    let id: String
    let source: Source
    let record: JSONValue
    let mission: String
    let leg: String
    let departure: EmpireEndpoint
    let destination: EmpireEndpoint
    let due: Date?
    let hostile: Bool

    // An incoming contact's origin is public routing information. Its flight only
    // counts as inbound traffic at the target, even if ownership has changed.
    var outboundBodyID: String? { source == .incoming ? nil : departure.bodyID }

    var sender: String? {
        if source == .incoming { return record["sender"].stringValue }
        if source == .missile && hostile { return record["attacker"].stringValue }
        return nil
    }

    var deadlineLabel: String {
        if source == .missile { return "Impact" }
        switch leg {
        case "Returning": return "Return"
        case "Holding": return "Departure"
        default: return "Arrival"
        }
    }

    // The route reads in travel direction. A recalled fleet starts partway back along it.
    func progress(at now: Date) -> Double? {
        guard source == .own, let due, let duration = record["duration_ms"].intValue, duration > 0 else { return nil }
        if leg == "Holding" { return 1 }
        return min(1, max(0, 1 - due.timeIntervalSince(now) * 1_000 / Double(duration)))
    }
}

enum EmpireTraffic {
    static func enabled(_ capability: String, in view: JSONValue) -> Bool {
        view["capabilities"].arrayValue.contains { $0["capability"].stringValue == capability && $0["enabled"] == true }
    }

    static func movements(in view: JSONValue) -> [EmpireMovement] {
        let own = view["missions"]["fleets"].arrayValue.compactMap { fleet -> EmpireMovement? in
            guard let id = fleet["id"].stringValue else { return nil }
            let intent = fleet["intent"], target = intent["destination"]
            let home = EmpireEndpoint(view: view, id: intent["origin"], at: fleet["origin"], kind: "Planet")
            let away = EmpireEndpoint(view: view, id: target["id"], at: fleet["destination"],
                                      kind: target["expected_kind"].stringValue ?? target["type"].stringValue)
            let returns = fleet["leg"] == "Returning"
            return EmpireMovement(id: id, source: .own, record: fleet,
                                  mission: FleetOrders.name(intent["mission"].stringValue ?? "Fleet"),
                                  leg: fleet["leg"].stringValue ?? "In flight", departure: returns ? away : home,
                                  destination: returns ? home : away, due: FleetDisplay.date(fleet["due_at"]), hostile: false)
        }

        // Incoming reports have no public fleet ID. Distinguish otherwise identical observations
        // without exposing private IDs or replacing a row when its intelligence improves.
        var occurrences = [String: Int]()
        let incoming = view["missions"]["incoming"].arrayValue.map { fleet in
            let mission = fleet["mission"].stringValue ?? "Fleet"
            let origin = EmpireEndpoint(view: view, id: fleet["origin_body"], at: fleet["origin"], kind: nil)
            let target = EmpireEndpoint(view: view, id: fleet["target"], at: .null, kind: nil)
            let key = ["incoming", fleet["sender"].stringValue ?? "", FleetAddress(origin.coordinates)?.display ?? "",
                       target.bodyID ?? "", mission, String(fleet["arrival_at"].intValue ?? 0)].joined(separator: "/")
            let occurrence = occurrences[key, default: 0]
            occurrences[key] = occurrence + 1
            return EmpireMovement(id: "\(key)/\(occurrence)", source: .incoming, record: fleet,
                                  mission: FleetOrders.name(mission), leg: "Incoming", departure: origin, destination: target,
                                  due: FleetDisplay.date(fleet["arrival_at"]), hostile: ["Attack","DestroyMoon","Espionage"].contains(mission))
        }

        let missiles = view["missiles"].arrayValue.compactMap { flight -> EmpireMovement? in
            guard let id = flight["id"].stringValue else { return nil }
            let outgoing = flight["outgoing"] == true
            let originBody = outgoing ? view["bodies"].arrayValue.first { $0["kind"] == "Planet" && $0["coordinates"] == flight["origin"] } : nil
            let origin = EmpireEndpoint(view: view, id: originBody?["id"] ?? .null, at: flight["origin"], kind: "Planet")
            let target = EmpireEndpoint(view: view, id: flight["target_body"], at: flight["target"], kind: flight["target_kind"].stringValue)
            return EmpireMovement(id: id, source: .missile, record: flight, mission: "Missile attack",
                                  leg: outgoing ? "Outbound" : "Incoming", departure: origin, destination: target,
                                  due: FleetDisplay.date(flight["arrival_at"]), hostile: !outgoing)
        }
        return (own + incoming + missiles).sorted {
            let lhs = $0.due ?? .distantFuture, rhs = $1.due ?? .distantFuture
            return lhs == rhs ? $0.id < $1.id : lhs < rhs
        }
    }
}
