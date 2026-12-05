import Foundation

struct SimulationUnitResult: Identifiable {
    let item: JSONValue
    let start: Int
    let remaining: Double
    var id: String { "\(item["kind"].stringValue ?? ""):\(item["id"].stringValue ?? "")" }
    var name: String { FleetOrders.name(item["id"].stringValue ?? "Unit") }
    var lost: Double { Double(start) - remaining }
}

struct SimulationResults {
    let samples: [JSONValue]
    let inputs: JSONValue
    let raiding: Bool
    let availableLoot: JSONValue
    let moon: Double?
    let recyclers: String?

    init(response: JSONValue, inputs: JSONValue, profile: JSONValue, moonBlocked: Bool) throws {
        let samples = response["samples"].arrayValue
        let bad = OrbitFailure.invalid("ios.simulation.response", "Combat simulation response has different rules or missing/invalid sample fields.")
        func resources(_ value: JSONValue) -> Bool { FleetOrders.resources.allSatisfy { Self.amount(value[$0]) != nil } }
        guard profile != .null, response["profile_hash"] == profile, samples.count == 10,
              let raiding = response["loot_rules_enabled"].boolValue else { throw bad }
        for sample in samples {
            guard ["AttackerVictory", "DefenderVictory", "Draw", "MutualDestruction"].contains(sample["outcome"].stringValue ?? ""),
                  let rounds = sample["rounds"].intValue, (0...100).contains(rounds),
                  resources(sample["debris"]), sample["estimated_loot"] == .null || resources(sample["estimated_loot"]),
                  Self.amount(sample["surviving_cargo_capacity"]) != nil else { throw bad }
            for side in SimulationSide.allCases {
                guard case let .array(units) = sample[side.rawValue.lowercased()],
                      units.allSatisfy({ $0["item"]["id"].stringValue != nil && $0["item"]["kind"].stringValue != nil &&
                          (0...SimulationDraft.unitLimit).contains($0["count"].intValue ?? -1) }) else { throw bad }
            }
        }
        guard response["available_loot"] == .null || resources(response["available_loot"]) else { throw bad }
        self.samples = samples
        self.inputs = inputs
        self.raiding = raiding
        availableLoot = response["available_loot"]
        let chances = samples.compactMap { $0["moon_chance_percent"].intValue }
        if moonBlocked || response["moons_enabled"] == false { moon = 0 }
        else if response["moons_enabled"] == true && chances.count == samples.count {
            moon = Double(chances.reduce(0, +)) / Double(samples.count)
        } else { moon = nil }
        let capacity = (Self.amount(response["recycler_capacity"]) ?? 0) / 1_000_000
        if capacity > 0 {
            let debris = samples.map { sample in
                FleetOrders.resources.reduce(Int64(0)) { $0 + (Self.amount(sample["debris"][$1]) ?? 0) / 1_000_000 }
            }
            func ceiling(_ n: Int64, _ d: Int64) -> Int64 { n / d + (n % d == 0 ? 0 : 1) }
            let estimate = ceiling(debris.reduce(0, +), capacity * Int64(samples.count))
            let max = ceiling(debris.max() ?? 0, capacity)
            recyclers = estimate == max ? estimate.formatted() : "\(estimate.formatted()) avg · \(max.formatted()) max"
        } else { recyclers = nil }
    }

    static func amount(_ v: JSONValue) -> Int64? {
        guard let raw = v.stringValue, let n = Int64(raw), n >= 0, String(n) == raw else { return nil }
        return n
    }

    var attackerWins: Int { samples.filter { $0["outcome"] == "AttackerVictory" }.count }
    var defenderWins: Int { samples.filter { $0["outcome"] == "DefenderVictory" }.count }
    var draws: Int { samples.count - attackerWins - defenderWins }
    var rounds: Double { Double(samples.compactMap { $0["rounds"].intValue }.reduce(0, +)) / Double(samples.count) }
    var hasHaul: Bool { samples.allSatisfy { $0["estimated_loot"] != .null } }

    static func mean(_ micro: [Decimal], fractional: Bool = false) -> String {
        guard !micro.isEmpty else { return "—" }
        var avg = micro.reduce(0, +) / Decimal(micro.count)
        var floor = Decimal()
        NSDecimalRound(&floor, &avg, 0, .down)
        return DevelopFormat.amount(NSDecimalNumber(decimal: floor).stringValue, exact: fractional)
    }

    func average(_ key: String, resource: String? = nil) -> String {
        Self.mean(samples.map { sample in
            let value = resource.map { sample[key][$0] } ?? sample[key]
            return Decimal(Self.amount(value) ?? 0)
        }, fractional: key == "estimated_loot")
    }

    private static func sum(_ resources: JSONValue) -> Decimal {
        FleetOrders.resources.reduce(Decimal(0)) { $0 + Decimal(amount(resources[$1]) ?? 0) }
    }
    var haulTotal: String { Self.mean(samples.map { Self.sum($0["estimated_loot"]) }, fractional: true) }
    var potential: String? { availableLoot == .null ? nil : Self.mean([Self.sum(availableLoot)]) }

    // Cargo planning follows the web's whole-resource allocation passes; the server supplies all loot caps and battle outcomes.
    var cargoShortfall: Int64? {
        guard raiding, availableLoot != .null else { return nil }
        let caps = FleetOrders.resources.map { (Self.amount(availableLoot[$0]) ?? 0) / 1_000_000 }
        let wins = samples.filter { $0["outcome"] == "AttackerVictory" }
        guard let smallestHold = wins.compactMap({ Self.amount($0["surviving_cargo_capacity"]) }).min() else { return nil }
        var low = caps.reduce(0, +), high = low * 3
        while low < high {
            let mid = (low + high) / 2
            var remaining = caps, free = mid
            for (i, divisor) in [(0, 3), (1, 2), (2, 1), (0, 2), (1, 1)] {
                let collected = min(remaining[i], free / Int64(divisor))
                remaining[i] -= collected
                free -= collected
            }
            if remaining.allSatisfy({ $0 == 0 }) { high = mid } else { low = mid + 1 }
        }
        return max(0, low - smallestHold / 1_000_000)
    }

    func units(_ side: SimulationSide) -> [SimulationUnitResult] {
        let key = side.rawValue.lowercased()
        let forces = [inputs[key]] + inputs[side.alliesKey].arrayValue
        var items: [JSONValue] = []
        for force in forces {
            for unit in force["units"].arrayValue where !items.contains(unit["item"]) { items.append(unit["item"]) }
        }
        return items.map { item in
            func count(_ units: [JSONValue]) -> Int {
                units.filter { $0["item"] == item }.compactMap { $0["count"].intValue }.reduce(0, +)
            }
            return .init(item: item, start: forces.reduce(0) { $0 + count($1["units"].arrayValue) },
                         remaining: Double(samples.reduce(0) { $0 + count($1[key].arrayValue) }) / Double(samples.count))
        }
    }
}
