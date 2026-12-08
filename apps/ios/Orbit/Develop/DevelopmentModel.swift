import Foundation

enum DevelopmentArea: String, CaseIterable, Identifiable {
    case resources = "Resources", facilities = "Facilities", research = "Research"
    case shipyard = "Shipyard", defense = "Defense"

    var id: Self { self }
    var representative: String {
        switch self {
        case .resources: "MetalMine"
        case .facilities: "RoboticsFactory"
        case .research: "ResearchLab"
        case .shipyard: "LightFighter"
        case .defense: "RocketLauncher"
        }
    }

    var catalogTitle: String {
        switch self {
        case .resources: "Resource buildings"
        case .facilities: "Facility buildings"
        case .research: "Technologies"
        case .shipyard: "Ships"
        case .defense: "Defenses and missiles"
        }
    }

    static let resourceOrder = ["MetalMine", "CrystalMine", "DeuteriumSynthesizer", "SolarPlant",
                                "FusionReactor", "MetalStorage", "CrystalStorage", "DeuteriumTank"]

    func includes(_ item: DevelopmentItem, on body: JSONValue) -> Bool {
        switch self {
        case .resources, .facilities:
            guard item.kind == "Building" else { return false }
            let resource = Self.resourceOrder.contains(item.id)
            guard (self == .resources) == resource else { return false }
            if body["kind"] == "Moon" { return item.supports(body) || body["levels"][item.id] != .null }
            return item.supports(body) || !["LunarBase", "SensorPhalanx", "JumpGate"].contains(item.id)
        case .research: return item.kind == "Research"
        case .shipyard: return item.kind == "Ship"
        case .defense: return item.kind == "Defense" || item.kind == "Missile"
        }
    }
}

enum DevelopFormat {
    static let resources = ["metal", "crystal", "deuterium"]

    static func label(_ key: String) -> String {
        key.replacingOccurrences(of: "([a-z])([A-Z])", with: "$1 $2", options: .regularExpression)
            .replacingOccurrences(of: "_", with: " ").capitalized
    }

    static func quantity(_ text: String) -> String? {
        guard !text.isEmpty, text.first != "0", text.utf8.allSatisfy({ (48...57).contains($0) }),
              Int64(text) != nil else { return nil }
        return text
    }

    /// Use decimal arithmetic so a wire amount above 2^53 keeps its last digits.
    static func amount(_ raw: String?, micro: Bool = true, exact: Bool = false) -> String {
        guard let raw, let number = Decimal(string: raw, locale: Locale(identifier: "en_US_POSIX")) else { return "—" }
        var result = micro ? number / 1_000_000 : number
        if !exact {
            var whole = Decimal()
            NSDecimalRound(&whole, &result, 0, .down)
            result = whole
        }
        return result.formatted(.number.precision(.fractionLength(0...(exact ? 6 : 0))))
    }

    static func duration(_ ms: Int) -> String {
        let seconds = max(ms / 1_000 + (ms % 1_000 == 0 ? 0 : 1), 0)
        return Duration.seconds(seconds).formatted(.units(allowed: [.days, .hours, .minutes, .seconds],
                                                           width: .abbreviated, maximumUnitCount: 2))
    }
}

struct DevelopmentItem: Identifiable {
    let entry: JSONValue
    let id: String
    let kind: String
    var name: String { DevelopFormat.label(id) }
    var isManufactured: Bool { ["Ship", "Defense", "Missile"].contains(kind) }

    init?(_ entry: JSONValue) {
        guard let id = entry["key"]["id"].stringValue, let kind = entry["key"]["kind"].stringValue else { return nil }
        self.id = id
        self.kind = kind
        self.entry = entry
    }

    func supports(_ body: JSONValue) -> Bool { entry["body_kinds"].arrayValue.contains(body["kind"]) }

    func status(in snapshot: DevelopmentSnapshot) -> String {
        if isManufactured {
            let count = snapshot.body["inventories"].arrayValue.first { $0["item"] == entry["key"] }?["count"].stringValue
            return "\(DevelopFormat.amount(count ?? "0", micro: false)) stationed"
        }
        guard let level = snapshot.level(kind: kind, id: id) else { return "Level unavailable" }
        return "Level \(level)"
    }

    func request(body id: String, quantity: String, demolition: Bool = false) -> JSONValue? {
        guard !id.isEmpty else { return nil }
        switch kind {
        case "Building": return ["type": .string(demolition ? "Demolition" : "Upgrade"), "body": .string(id), "building": .string(self.id)]
        case "Research": return ["type": "Research", "host": .string(id), "research": .string(self.id)]
        case "Ship", "Defense", "Missile":
            guard let count = DevelopFormat.quantity(quantity) else { return nil }
            return ["type": "Manufacture", "body": .string(id), "item": entry["key"], "quantity": .string(count)]
        default: return nil
        }
    }
}

struct DevelopmentSnapshot {
    let view: JSONValue
    let body: JSONValue
    var production: JSONValue {
        view["progression"]["production"].arrayValue.first { $0["body"] == body["id"] } ?? .null
    }
    func isLevelInProgress(_ item: DevelopmentItem) -> Bool {
        switch item.kind {
        case "Building":
            return view["constructions"].arrayValue.contains { $0["body"] == body["id"] && $0["building"].stringValue == item.id }
        case "Research":
            return view["progression"]["research_operation"]["research"].stringValue == item.id
        default:
            return false
        }
    }
    func level(kind: String, id: String) -> Int? {
        if kind == "Building" { return body["levels"][id].intValue }
        return view["research"].arrayValue.first { $0["research"].stringValue == id }?["level"].intValue ?? 0
    }
    func requirement(_ value: JSONValue) -> (name: String, required: Int, current: Int)? {
        let building = value["building"].stringValue
        guard let id = building ?? value["research"].stringValue, let needed = value["level"].intValue else { return nil }
        return (DevelopFormat.label(id), needed, level(kind: building == nil ? "Research" : "Building", id: id) ?? 0)
    }
    func catalog(_ area: DevelopmentArea) -> [DevelopmentItem] {
        let entries = view["catalog"].arrayValue.compactMap(DevelopmentItem.init).filter { area.includes($0, on: body) }
        guard area == .resources else { return entries }
        return entries.sorted { (DevelopmentArea.resourceOrder.firstIndex(of: $0.id) ?? Int.max)
                              < (DevelopmentArea.resourceOrder.firstIndex(of: $1.id) ?? Int.max) }
    }
}

/// A command is valid only for the same bound request and returned terms that the player inspected.
struct DevelopmentQuote {
    let reply: JSONValue
    let request: JSONValue
    let binding: JSONValue
    var terms: JSONValue { reply["terms"] }
    var blockers: [JSONValue] { reply["blockers"].arrayValue }

    init?(reply: JSONValue, request: JSONValue, binding: JSONValue) {
        guard binding != .null, reply["binding"] == binding, reply["request"] == request,
              case .array = reply["blockers"] else { return nil }
        self.reply = reply
        self.request = request
        self.binding = binding
    }

    func command(for currentRequest: JSONValue?, binding currentBinding: JSONValue) -> JSONValue? {
        guard currentBinding == binding, currentRequest == request, blockers.isEmpty, terms != .null,
              let hash = reply["terms_hash"].stringValue, !hash.isEmpty else { return nil }
        let operation: String
        switch request["type"] {
        case "Upgrade": operation = "StartUpgrade"
        case "Demolition": operation = "StartDemolition"
        case "Research": operation = "StartResearch"
        case "Manufacture": operation = "StartManufacture"
        default: return nil
        }
        var payload = request.objectValue
        payload["type"] = .string(operation)
        payload["expected_terms_hash"] = .string(hash)
        return .object(payload)
    }
}

struct DevelopmentConfirmation {
    let commandID: String?
    private let request: JSONValue
    private let operationIDs: Set<String>
    private let targetLevel: Int?
    private let queuePosition: Int?

    init(quote: DevelopmentQuote, receipt: JSONValue) {
        commandID = receipt["command_id"].stringValue
        request = quote.request
        operationIDs = Set(receipt["result_ids"].arrayValue.compactMap(\.stringValue))
        targetLevel = quote.terms["target_level"].intValue
        queuePosition = quote.reply["queue_position"].intValue
    }

    func message(for item: DevelopmentItem, snapshot: DevelopmentSnapshot) -> String? {
        let research = item.kind == "Research"
        guard request[research ? "host" : "body"] == snapshot.body["id"] else { return nil }
        if item.isManufactured {
            return request["item"] == item.entry["key"] ? "\(item.name) order accepted." : nil
        }
        let key = research ? "research" : "building"
        guard request[key].stringValue == item.id, let targetLevel else { return nil }
        let operations = research ? [snapshot.view["progression"]["research_operation"]]
                                  : snapshot.view["constructions"].arrayValue.filter { $0["body"] == snapshot.body["id"] }
        let committed = operations.first { $0["id"].stringValue.map(operationIDs.contains) == true }
        let demolition = request["type"] == "Demolition"
        if let queuePosition {
            // The receipt identifies the active operation. Its waiting orders have no IDs.
            guard let waiting = committed?["waiting"].arrayValue, queuePosition >= 2,
                  waiting.indices.contains(queuePosition - 2) else { return nil }
            let entry = waiting[queuePosition - 2]
            guard entry[key].stringValue == item.id, entry["target_level"].intValue == targetLevel,
                  research ? entry["host"] == request["host"] : entry["action"] == request["type"] else { return nil }
            return demolition ? "Demolition of \(item.name) to level \(targetLevel) queued."
                              : "\(item.name) level \(targetLevel) queued."
        }
        if let committed, committed[key].stringValue == item.id, committed["target_level"].intValue == targetLevel,
           !research || committed["host"] == request["host"] {
            if demolition { return "\(item.name) demolition started." }
            return research ? "\(item.name) research started." : "\(item.name) upgrade started."
        }
        guard let current = snapshot.level(kind: item.kind, id: item.id),
              demolition ? current <= targetLevel : current >= targetLevel else { return nil }
        return "\(item.name) reached level \(targetLevel)."
    }
}
