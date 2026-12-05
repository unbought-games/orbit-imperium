import Foundation

enum ColonyResource: String, CaseIterable, Identifiable {
    case metal, crystal, deuterium, energy
    var id: Self { self }
    var name: String { rawValue.capitalized }
    var storageBuilding: String? {
        switch self {
        case .metal: "MetalStorage"
        case .crystal: "CrystalStorage"
        case .deuterium: "DeuteriumTank"
        case .energy: nil
        }
    }
}

struct ColonyResourceReading {
    let resource: ColonyResource
    let amount: Decimal?
    let capacity: Decimal?
    let rate: Decimal?
    let supply: Decimal?
    let demand: Decimal?
    let utilization: Decimal?

    init(_ resource: ColonyResource, body: JSONValue, production: JSONValue) {
        self.resource = resource
        let key = resource.rawValue
        supply = Self.number(body["energy"]["supply"])
        demand = Self.number(body["energy"]["demand"])
        utilization = Self.number(body["energy"]["utilization"])
        if resource == .energy, let supply, let demand {
            amount = supply - demand
        } else {
            amount = Self.number(body["amounts"][key])
        }
        capacity = Self.number(body["capacity"][key])
        var hourly: Decimal?
        if body["production"] != .null {
            hourly = Self.number(body["production"][key])
        } else if resource == .deuterium {
            let net = production["net_deuterium_per_hour"]
            hourly = Self.number(net["magnitude"]).map { net["sign"] == "Negative" ? -$0 : $0 }
        } else {
            hourly = Self.number(production["gross_per_hour"][key])
        }
        if let hourly, let amount, hourly < 0 && amount == 0 {
            rate = 0
        } else if let hourly, let amount, let capacity, hourly > 0 && amount >= capacity {
            rate = 0
        } else {
            rate = hourly
        }
    }

    var storageFull: Bool {
        guard let capacity, let amount else { return false }
        return capacity > 0 && amount >= capacity
    }

    var shortfall: Bool { resource == .energy && (amount ?? 0) < 0 }

    static func number(_ value: JSONValue) -> Decimal? {
        value.stringValue.flatMap { Decimal(string: $0, locale: Locale(identifier: "en_US_POSIX")) }
    }

    static func whole(_ micro: Decimal?, divisor: Decimal = 1_000_000) -> String {
        guard let micro else { return "—" }
        return floor(micro / divisor).formatted(.number.precision(.fractionLength(0)))
    }

    static func compact(_ micro: Decimal?) -> String {
        guard let micro else { return "—" }
        let units = micro / 1_000_000
        let magnitude = abs(floor(units))
        let suffixes: [(Decimal, String)] = [(1_000_000_000_000, "T"), (1_000_000_000, "B"), (1_000_000, "M"), (1_000, "K")]
        guard let (scale, suffix) = suffixes.first(where: { magnitude >= $0.0 }) else { return whole(micro) }
        let precision: Decimal = magnitude < 10 * scale ? 10 : 1
        let value = floor(units / scale * precision) / precision
        return value.formatted(.number.precision(.fractionLength(0...1))) + suffix
    }

    private static func floor(_ number: Decimal) -> Decimal {
        var value = number, result = Decimal()
        NSDecimalRound(&result, &value, 0, .down)
        return result
    }
}
