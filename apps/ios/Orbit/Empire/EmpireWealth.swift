import Foundation

struct EmpireResourceWealth: Identifiable {
    let resource: String
    let worlds: Decimal?
    let inFlight: Decimal?

    var id: String { resource }
    var total: Decimal? {
        guard let worlds, let inFlight else { return nil }
        return worlds + inFlight
    }

    static func readings(in overview: JSONValue, at serverTime: Int? = nil) -> [Self] {
        let stocks = overview["bodies"].arrayValue.map { EmpireWorldStock(overview: overview, body: $0, at: serverTime) }
        return [.metal, .crystal, .deuterium].map { (resource: ColonyResource) in
            let worlds = stocks.reduce(Optional(Decimal.zero)) { sum, stock -> Decimal? in
                guard let sum, let amount = stock.amount(resource) else { return nil }
                return sum + amount
            }
            let fleets = overview["missions"]["fleets"]
            let cargo = fleets.arrayValue.reduce(Optional(Decimal.zero)) { sum, fleet -> Decimal? in
                guard let sum, let value = ColonyResourceReading.number(fleet["cargo"][resource.rawValue]) else { return nil }
                return sum + value
            }
            return Self(resource: resource.rawValue, worlds: overview["bodies"] == .null ? nil : worlds,
                        inFlight: fleets == .null ? nil : cargo)
        }
    }
}

struct EmpireWorldStock {
    let body: JSONValue
    let production: JSONValue
    private let elapsed: Int

    init(overview: JSONValue, body: JSONValue, at serverTime: Int?) {
        self.body = body
        let progression = overview["progression"]
        let id = body["id"]
        production = progression["production"].arrayValue.first { $0["body"] == id } ?? .null
        let builds = overview["constructions"].arrayValue.filter { $0["body"] == id }
        let manufacturing = progression["manufacturing"].arrayValue.filter { $0["body"] == id }
        let deadlines = [overview["progress"]["projection_limit"], production["fusion_reactor"]["projection_limit"],
                     progression["research_operation"]["due_at"]] + builds.map { $0["due_at"] } + manufacturing.map { $0["next_due_at"] }

        if let now = serverTime, let base = overview["as_of_ms"].intValue, overview["progress"] != .null {
            let horizon = deadlines.compactMap(\.intValue).reduce(now, min)
            elapsed = max(0, horizon - base)
        } else { elapsed = 0 }
    }

    func amount(_ resource: ColonyResource) -> Decimal? {
        let reading = ColonyResourceReading(resource, body: body, production: production)
        guard let amount = reading.amount, elapsed > 0, let rate = reading.rate,
              let capacity = reading.capacity, rate != 0 else { return reading.amount }
        var change = rate * Decimal(elapsed) / 3_600_000, whole = Decimal.zero
        NSDecimalRound(&whole, &change, 0, rate < 0 ? .up : .down)
        return rate < 0 ? max(0, amount + whole) : min(capacity, amount + whole)
    }
}
