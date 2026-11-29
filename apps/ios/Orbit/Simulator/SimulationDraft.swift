import Foundation

enum SimulationSide: String, CaseIterable {
    case attacker = "Attacker", defender = "Defender"

    var limit: Int { self == .attacker ? 15 : 16 }
    var alliesKey: String { self == .attacker ? "attacking_allies" : "defending_allies" }
}

struct SimulationParticipant: Identifiable, Equatable {
    let id: String
    let side: SimulationSide
    let slot: Int?
    var primary: Bool { slot == nil }
    var title: String {
        guard let slot else { return side.rawValue }
        return "\(side == .attacker ? "Attacking" : "Defending") ally \(slot)"
    }
    static func primary(_ side: SimulationSide) -> Self { Self(id: side.rawValue, side: side, slot: nil) }
}

struct SimulationField: Identifiable {
    let name: String
    let kind: String
    let group: String
    let item: JSONValue
    let initial: String?
    var available: String?
    var source: String = ""
    var id: String { "\(kind).\(name)" }
    var label: String { FleetOrders.name(name) }
    var maximum: Int { kind == "Research" ? 100 : SimulationDraft.unitLimit }

    func annotation(_ value: String) -> String {
        let changed = (value.isEmpty ? "0" : value) != (initial ?? "0")
        if source == "Report" {
            if changed { return initial.map { "Report showed \($0)" } ?? "Not observed · entered manually" }
            return initial == nil ? "Not observed · assumed zero" : "Observed"
        }
        return source == "Your research" && changed ? "Changed from \(initial ?? "0")" : source
    }
}

struct SimulationContext {
    static let technologies = ["WeaponsTechnology", "ShieldingTechnology", "ArmourTechnology"]
    private static let civil = ["SmallCargo", "LargeCargo", "EspionageProbe", "Recycler", "ColonyShip", "SolarSatellite"]
    let view: JSONValue
    let body: JSONValue
    let report: JSONValue?
    let units: [JSONValue]

    init(view: JSONValue, body: JSONValue, report: JSONValue? = nil) {
        self.view = view
        self.body = body
        self.report = report
        func cost(_ entry: JSONValue) -> Decimal? {
            guard case let .array(values) = entry["ship_statistics"]["cost"] else { return nil }
            return values.compactMap { $0.stringValue.flatMap { Decimal(string: $0) } }.reduce(0, +)
        }
        self.units = view["catalog"].arrayValue.filter {
            ["Ship", "Defense"].contains($0["key"]["kind"].stringValue ?? "") &&
                ($0["technical_data"]["combat"] != .null || $0["ship_statistics"]["combat"] != .null)
        }.sorted {
            let lhs = $0["key"], rhs = $1["key"]
            if lhs["kind"] != rhs["kind"] { return lhs["kind"] == "Ship" }
            guard lhs["kind"] == "Ship" else { return false }
            let left = lhs["id"].stringValue ?? "", right = rhs["id"].stringValue ?? ""
            if Self.civil.contains(left) != Self.civil.contains(right) { return !Self.civil.contains(left) }
            let lc = cost($0), rc = cost($1)
            if let lc, let rc, lc != rc { return lc < rc }
            if (lc == nil) != (rc == nil) { return lc != nil }
            return left < right
        }
    }

    func research(_ id: String) -> String {
        String(view["research"].arrayValue.first { $0["research"].stringValue == id }?["level"].intValue ?? 0)
    }

    func stationed(_ item: JSONValue) -> String {
        body["inventories"].arrayValue.first { $0["item"] == item }?["count"].stringValue ?? "0"
    }

    func fields(_ participant: SimulationParticipant, imported: Bool) -> [SimulationField] {
        let primaryDefense = participant == .primary(.defender)
        let primaryAttack = participant == .primary(.attacker)
        let observation = primaryDefense && !imported ? report : nil
        let source = !primaryDefense ? "" : imported ? "Imported" : observation == nil ? "" : "Report"
        var result = Self.technologies.map { id in
            let section = observation?["research"]
            let observed = section?["visibility"] == "Known" ? section?["value"][id].intValue.map(String.init) : nil
            return SimulationField(name: id, kind: "Research", group: "Technologies", item: .null,
                                   initial: primaryAttack ? research(id) : observed,
                                   source: primaryAttack ? "Your research" : source)
        }
        for unit in units {
            let key = unit["key"]
            guard let id = key["id"].stringValue, let kind = key["kind"].stringValue,
                  primaryDefense || (kind == "Ship" && unit["mobile"] == true) else { continue }
            let section = observation?[kind == "Ship" ? "fleet" : "defenses"]
            let observed = section?["visibility"] == "Known"
                ? section?["value"].arrayValue.first { $0["item"] == key }?["count"].stringValue ?? "0" : nil
            result.append(SimulationField(name: id, kind: kind, group: kind == "Defense" ? "Defenses" : Self.civil.contains(id) ? "Civil ships" : "Military ships",
                                          item: key, initial: observed, available: primaryAttack ? stationed(key) : nil, source: source))
        }
        return result
    }

    func unsupported(_ stacks: [JSONValue]) -> Bool {
        stacks.contains { stack in
            stack["item"]["kind"] != "Missile" && stack["count"] != "0" &&
                !units.contains { $0["key"] == stack["item"] }
        }
    }
}

struct SimulationProblem: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

struct SimulationDraft: Equatable {
    static let unitLimit = 20_000
    private(set) var allies: [SimulationParticipant] = []
    private(set) var edits: [String: [String: String]] = [:]
    private(set) var imported: String?
    private(set) var importedMoonBlocked = false
    private(set) var attached = true
    var participants: [SimulationParticipant] { SimulationSide.allCases.map(SimulationParticipant.primary) + allies }

    mutating func add(_ side: SimulationSide) {
        let slots = allies.filter { $0.side == side }.compactMap(\.slot)
        guard let slot = (1...side.limit).first(where: { !slots.contains($0) }) else { return }
        allies.append(.init(id: UUID().uuidString, side: side, slot: slot))
    }

    mutating func remove(_ participant: SimulationParticipant) {
        allies.removeAll { $0.id == participant.id }
        edits.removeValue(forKey: participant.id)
    }

    func value(_ field: SimulationField, _ participant: SimulationParticipant) -> String {
        edits[participant.id]?[field.id] ?? field.initial ?? "0"
    }

    mutating func set(_ value: String, _ field: SimulationField, _ participant: SimulationParticipant) {
        edits[participant.id, default: [:]][field.id] = value.replacingOccurrences(of: ",", with: "")
    }

    static func number(_ text: String, max: Int = unitLimit) -> Int? {
        if text.isEmpty || text == "0" { return 0 }
        guard text.first != "0", text.utf8.allSatisfy({ (48...57).contains($0) }), let n = Int(text), n <= max else { return nil }
        return n
    }

    func units(_ participant: SimulationParticipant, in context: SimulationContext) -> Int {
        context.fields(participant, imported: imported != nil).filter { $0.kind != "Research" }
            .compactMap { Self.number(value($0, participant)) }.reduce(0, +)
    }

    mutating func clearReport(in context: SimulationContext) {
        let defender = SimulationParticipant.primary(.defender)
        let fields = context.fields(defender, imported: imported != nil)
        edits[defender.id] = Dictionary(uniqueKeysWithValues: fields.map { ($0.id, value($0, defender)) })
        attached = false
    }

    mutating func restoreReport() {
        imported = nil
        importedMoonBlocked = false
        edits.removeValue(forKey: SimulationParticipant.primary(.defender).id)
    }

    mutating func useColony(in context: SimulationContext, includeShips: Bool) throws {
        let body = context.body
        guard case .array = body["inventories"], case .array = context.view["research"],
              context.view["bodies"].arrayValue.contains(where: { $0["id"] == body["id"] }) else {
            throw SimulationProblem("Reconnect and select an owned planet or moon to import its forces.")
        }
        let stacks = body["inventories"].arrayValue.filter { $0["item"]["kind"] == "Defense" || (includeShips && $0["item"]["kind"] == "Ship") }
        guard !context.unsupported(stacks) else { throw SimulationProblem("This colony has units the current combat rules do not support. Its forces could not be imported.") }
        let defender = SimulationParticipant.primary(.defender)
        var values: [String: String] = [:]
        for field in context.fields(defender, imported: true) {
            values[field.id] = field.kind == "Research" ? context.research(field.name)
                : field.kind == "Ship" && !includeShips ? "0" : context.stationed(field.item)
        }
        edits[defender.id] = values
        importedMoonBlocked = body["kind"] == "Moon" || context.view["bodies"].arrayValue.contains {
            $0["kind"] == "Moon" && $0["coordinates"] == body["coordinates"]
        }
        let date = FleetDisplay.date(context.view["as_of_ms"])?.formatted(date: .abbreviated, time: .shortened)
        imported = [ColonyLabel.name(body), FleetAddress(body["coordinates"])?.display,
                    includeShips ? "with stationed ships" : "without stationed ships", date].compactMap { $0 }.joined(separator: " · ")
    }

    func prepare(_ context: SimulationContext) -> Result<JSONValue, SimulationProblem> {
        let report = attached && imported == nil ? context.report : nil
        let observed = ["fleet", "defenses"].compactMap { report?[$0] }.filter { $0["visibility"] == "Known" }
        guard !context.unsupported(observed.flatMap { $0["value"].arrayValue }) else {
            return .failure(.init("This report includes unsupported forces. Replace the defender to simulate a different plan."))
        }
        var inputs: [String: JSONValue] = [:]
        if let section = report?["resources"], section["visibility"] == "Known" { inputs["observed_resources"] = section["value"] }
        var total = 0
        for participant in participants {
            var levels: [JSONValue] = [], units: [JSONValue] = []
            for field in context.fields(participant, imported: imported != nil) {
                guard let n = Self.number(value(field, participant), max: field.maximum) else {
                    return .failure(.init("\(participant.title) · \(field.label) must be a whole number from 0 to \(field.maximum.formatted())."))
                }
                if field.kind == "Research" { levels.append(.int(Int64(n))) }
                else if n > 0 {
                    units.append(["item": field.item, "count": .int(Int64(n))])
                    total += n
                }
            }
            guard !units.isEmpty || participant == .primary(.defender) else {
                return .failure(.init(participant.primary ? "Add at least one attacking ship." : "Add a ship to \(participant.title.lowercased()) or remove the fleet."))
            }
            let force: JSONValue = ["technology": .array(levels), "units": .array(units)]
            if participant.primary { inputs[participant.side.rawValue.lowercased()] = force }
            else { inputs[participant.side.alliesKey] = .array((inputs[participant.side.alliesKey]?.arrayValue ?? []) + [force]) }
        }
        guard total <= Self.unitLimit else { return .failure(.init("Keep all fleets combined to 20,000 units or fewer.")) }
        return .success(.object(inputs))
    }
}
