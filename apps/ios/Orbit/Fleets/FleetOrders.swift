import Foundation

struct FleetAddress: Equatable, Hashable {
    let galaxy: Int
    let system: Int
    let position: Int

    init?(_ json: JSONValue) {
        guard let galaxy = json["galaxy"].intValue, let system = json["system"].intValue,
              let position = json["position"].intValue else { return nil }
        self.galaxy = galaxy
        self.system = system
        self.position = position
    }

    var display: String { "[\(galaxy):\(system):\(position)]" }
    var json: JSONValue {
        ["galaxy": .int(Int64(galaxy)), "system": .int(Int64(system)), "position": .int(Int64(position))]
    }
}

enum FleetMission: String, CaseIterable, Identifiable {
    case transport = "Transport", deploy = "Deploy", attack = "Attack", espionage = "Espionage"
    case harvest = "Harvest", colonize = "Colonize", hold = "Hold", destroyMoon = "DestroyMoon"
    var id: Self { self }
    var name: String { self == .destroyMoon ? "Destroy moon" : rawValue }
    var explanation: String {
        switch self {
        case .transport: "Deliver cargo, then return home."
        case .deploy: "Move ships and cargo to another body you own."
        case .attack: "Surviving ships return with any loot."
        case .espionage: "Send probes to gather intelligence."
        case .harvest: "Collect debris with recyclers and bring it home."
        case .colonize: "Settle this orbit with a colony ship. Escorts return home."
        case .hold: "Defend an ally or friend, then return home."
        case .destroyMoon: "Attempt to destroy this moon. The entire fleet and its cargo may be lost."
        }
    }
}

struct FleetTarget: Identifiable {
    enum Kind: String {
        case planet = "Planet", moon = "Moon", debris = "Debris", empty = "EmptyPosition", site = "Site"
        var symbol: String {
            switch self {
            case .planet: "globe.europe.africa.fill"
            case .moon: "moon.fill"
            case .debris: "sparkles"
            case .empty: "circle.dashed"
            case .site: "antenna.radiowaves.left.and.right"
            }
        }
    }

    let kind: Kind
    let address: FleetAddress
    let title: String
    let subtitle: String
    let identity: JSONValue
    let owner: JSONValue
    let missions: [FleetMission]
    var warWindow: JSONValue = .null
    var recommendation: [String] = []
    var briefing: String? = nil
    var stock: JSONValue = .null
    var id: String { "\(address.display)-\(kind.rawValue)-\(identity.stringValue ?? identity["id"].stringValue ?? "")" }

    var resolve: [String: JSONValue] {
        if kind == .site { return ["type": "ResolveMissionSite", "selection": identity] }
        var selection: JSONValue
        switch kind {
        case .planet, .moon: selection = ["type": "BodyAt", "kind": .string(kind.rawValue), "coordinates": address.json]
        case .empty: selection = ["type": "EmptyPositionAt", "coordinates": address.json]
        case .debris: selection = ["type": "DebrisAt", "coordinates": address.json]
        case .site: preconditionFailure("Handled above")
        }
        return ["type": "ResolveDestination", "selection": selection]
    }

    func matches(_ destination: JSONValue) -> Bool {
        switch kind {
        case .planet, .moon:
            return destination["type"] == "Body" && destination["id"] == identity &&
                destination["expected_owner"] == owner && destination["expected_kind"].stringValue == kind.rawValue
        case .site:
            return destination["type"] == "Site" && destination["selection"] == identity
        case .debris:
            return destination["type"] == "Debris" && destination["coordinates"] == address.json &&
                destination["field_identity"] == identity
        case .empty:
            return destination["type"] == "EmptyPosition" && destination["coordinates"] == address.json &&
                destination["slot_revision"].stringValue != nil
        }
    }
}

enum FleetOrders {
    static let resources = ["metal", "crystal", "deuterium"]

    static func targets(position: JSONValue, galaxy: JSONValue, overview: JSONValue, origin: String) -> [FleetTarget] {
        guard let at = FleetAddress(position["coordinates"]) else { return [] }
        let body = position["body"]
        let owner = body["owner"]
        let mine = owner == overview["binding"]["player"]
        let enabled = Set(overview["capabilities"].arrayValue.compactMap {
            $0["enabled"] == true ? $0["capability"].stringValue : nil
        })
        var targets: [FleetTarget] = []
        func available(_ choices: [FleetMission]) -> [FleetMission] { choices.filter { enabled.contains($0.rawValue) } }
        for kind in [FleetTarget.Kind.planet, .moon] {
            let object = kind == .planet ? body : position["moon"]
            guard let id = object["id"].stringValue else { continue }
            let label = galaxy["player_names"][owner.stringValue ?? ""].stringValue ?? "Another player"
            let vacation = body["vacation"] == true
            let protected = body["attack_blocker"] == "BeginnerProtected"
            var choices: [FleetMission] = []
            if id != origin && !vacation {
                choices = mine ? [.deploy, .transport] : [.transport, .hold]
                if !mine && body["attack_blocker"] == .null {
                    choices.append(.attack)
                    if kind == .moon { choices.append(.destroyMoon) }
                }
                if !mine && body["espionage_eligible"] == true { choices.append(.espionage) }
            }
            let detail = id == origin ? "Departure \(kind.rawValue.lowercased())" : mine ? "Your \(kind.rawValue.lowercased())" : label
            let status = vacation ? " · Vacation" : protected ? " · Protected" : ""
            targets.append(.init(kind: kind, address: at, title: object["name"].stringValue ?? kind.rawValue,
                                 subtitle: detail + status, identity: .string(id), owner: owner, missions: available(choices), warWindow: body["war_with_viewer"]))
        }
        if body == .null {
            let abandoned = position["abandoned_until"] != .null
            targets.append(.init(kind: .empty, address: at, title: abandoned ? "Abandoned planet" : "Empty position",
                                 subtitle: abandoned ? "Awaiting clearance" : "", identity: .null, owner: .null,
                                 missions: abandoned ? [] : available([.colonize])))
        }
        if let identity = position["debris"]["field_identity"].stringValue {
            targets.append(.init(kind: .debris, address: at, title: "Debris field", subtitle: "",
                                 identity: .string(identity), owner: .null, missions: available([.harvest]), stock: position["debris"]))
        }
        return targets
    }

    static func site(_ entry: JSONValue) -> FleetTarget? {
        let site = entry["site"]
        guard let at = FleetAddress(site["destination"]["coordinates"]),
              let title = entry["title"].stringValue, site["destination"]["selection"]["id"].stringValue != nil else { return nil }
        let retired = site["retired"] == true
        let busy = entry["busy"] == true
        return .init(kind: .site, address: at, title: title,
                     subtitle: retired ? "Completed" : busy ? "Mission in progress" : "Personal site",
                     identity: site["destination"]["selection"], owner: .null, missions: retired || busy ? [] : [.attack],
                     recommendation: entry["recommended_ships"].arrayValue.compactMap(\.stringValue),
                     briefing: entry["briefing"].stringValue, stock: site["remaining_stock"])
    }

    static func inventory(body: JSONValue, catalog: JSONValue) -> [String: Int64] {
        let mobile = Set(catalog.arrayValue.compactMap {
            $0["key"]["kind"] == "Ship" && $0["mobile"] == true ? $0["key"]["id"].stringValue : nil
        })
        var inventory: [String: Int64] = [:]
        for stack in body["inventories"].arrayValue where stack["item"]["kind"] == "Ship" {
            if let ship = stack["item"]["id"].stringValue, mobile.contains(ship),
               let raw = stack["count"].stringValue, let count = Int64(raw), count > 0 { inventory[ship] = count }
        }
        return inventory
    }

    static func quantity(_ text: String) -> Int64? {
        if text.isEmpty { return 0 }
        let digits = text.replacingOccurrences(of: ",", with: "")
        guard !digits.isEmpty, digits.utf8.allSatisfy({ (48...57).contains($0) }) else { return nil }
        return Int64(digits)
    }

    static func amount(_ value: JSONValue, wholeUnits: Bool = false) -> String {
        guard let raw = value.stringValue, let number = Int64(raw) else { return "—" }
        return (wholeUnits ? number : number / 1_000_000).formatted()
    }

    static func name(_ wire: String) -> String {
        wire.replacingOccurrences(of: "([a-z])([A-Z])", with: "$1 $2", options: .regularExpression)
    }

    static func time(_ milliseconds: Int) -> String {
        Duration.milliseconds(milliseconds).formatted(.units(allowed: [.days, .hours, .minutes, .seconds], width: .abbreviated, maximumUnitCount: 3))
    }
}

struct FleetManifest {
    var ships: [String: String] = [:]
    var cargo: [String: String] = [:]
    var fillRemaining = false
    var speed = 100
    var holdHours = 1

    func problem(mission: FleetMission, inventory: [String: Int64], balances: JSONValue) -> String? {
        for (ship, entered) in ships {
            guard let count = FleetOrders.quantity(entered) else { return "Enter a whole number of \(FleetOrders.name(ship)) ships." }
            if count > inventory[ship, default: 0] { return "There are only \(inventory[ship, default: 0].formatted()) \(FleetOrders.name(ship)) ships available." }
        }
        if !ships.values.contains(where: { (FleetOrders.quantity($0) ?? 0) > 0 }) { return "Select ships to review a flight." }
        let required: [FleetMission: String] = [.colonize: "ColonyShip", .harvest: "Recycler", .espionage: "EspionageProbe", .destroyMoon: "Dreadnought"]
        if let ship = required[mission], (FleetOrders.quantity(ships[ship] ?? "") ?? 0) == 0 { return "Select at least one \(FleetOrders.name(ship))." }
        for key in FleetOrders.resources {
            guard let count = FleetOrders.quantity(cargo[key] ?? ""), count <= Int64.max / 1_000_000 else {
                return "Enter a whole \(key) amount within your available balance."
            }
            if let raw = balances[key].stringValue, let balance = Int64(raw), count > balance / 1_000_000 {
                return "Reduce \(key) to the available amount."
            }
        }
        return nil
    }

    func intent(origin: String, owner: String, destination: JSONValue, mission: FleetMission) -> JSONValue {
        let stacks: [JSONValue] = ships.keys.sorted().compactMap { key in
            guard let n = FleetOrders.quantity(ships[key] ?? ""), n > 0 else { return nil }
            return ["owner": .string(owner), "ship_type": .string(key), "count": .string(String(n))]
        }
        var resources: [String: JSONValue] = [:]
        for key in FleetOrders.resources {
            let n = FleetOrders.quantity(cargo[key] ?? "") ?? 0
            resources[key] = .string(n == 0 ? "0" : "\(n)000000")
        }
        var fields: [String: JSONValue] = ["origin": .string(origin), "destination": destination, "mission": .string(mission.rawValue),
                                          "ships": .array(stacks), "cargo": .object(resources), "speed_percent": .int(Int64(speed))]
        let open = FleetOrders.resources.filter { (cargo[$0] ?? "").isEmpty }
        if fillRemaining && !open.isEmpty {
            fields["cargo_fill"] = ["minimum": .object(resources), "groups": [.array(open.map { .string($0.capitalized) })]]
        }
        if mission == .hold { fields["hold_hours"] = .int(Int64(holdHours)) }
        return .object(fields)
    }
}
