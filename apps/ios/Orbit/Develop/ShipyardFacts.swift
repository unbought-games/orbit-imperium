import Foundation

struct ShipyardFact: Identifiable {
    let label: String
    let value: String
    var resource: String?
    var id: String { label }
}

/// Each figure is read from the active universe's projection. A missing research observation
/// leaves the affected statistic unknown rather than treating a missing level as level zero.
enum ShipyardFacts {
    private static func number(_ raw: JSONValue) -> Decimal? { ColonyResourceReading.number(raw) }

    private static func whole(_ value: Decimal) -> Decimal {
        var value = value
        var rounded = Decimal()
        NSDecimalRound(&rounded, &value, 0, .down)
        return rounded
    }

    private static func format(_ value: Decimal?, scale: Decimal = 1) -> String {
        guard let value else { return "Unavailable" }
        return (value / scale).formatted(.number.precision(.fractionLength(0...5)))
    }

    private static func adjusted(_ base: JSONValue, ratio: JSONValue, level: Int?, exact: Bool = false) -> Decimal? {
        let fraction = ratio.arrayValue
        guard let base = number(base), fraction.count == 2, let n = number(fraction[0]),
              let d = number(fraction[1]), d > 0, let level, level >= 0 else { return nil }
        let calculated = base * (d + n * Decimal(level)) / d
        let rounded = whole(calculated)
        return exact && calculated != rounded ? nil : rounded
    }

    static func rows(for item: DevelopmentItem, research: [JSONValue], current: Bool) -> [ShipyardFact] {
        let stats = item.entry["ship_statistics"]
        let p = stats["propulsion"], c = stats["combat"]
        func level(_ id: String?) -> Int? {
            guard let id else { return nil }
            return research.first { $0["research"].stringValue == id }?["level"].intValue
        }
        var profile = p
        var drive = p["drive"].stringValue
        if current {
            for (key, replacementDrive) in [("hyperspace_upgrade", "HyperspaceDrive"), ("impulse_upgrade", "ImpulseDrive")] {
                let replacement = p[key]
                guard replacement != .null else { continue }
                if let completed = level(replacementDrive), let threshold = replacement["minimum_level"].intValue {
                    if completed >= threshold { profile = replacement; drive = replacementDrive }
                } else { profile = .null; drive = nil }
                break
            }
        }
        var cargo = number(p["cargo_capacity"])
        if current, let percent = p["cargo_percent_per_level"].intValue, percent > 0, let base = cargo, base > 0 {
            cargo = level("HyperspaceTechnology").map { whole(base * (100 + Decimal(percent) * Decimal($0)) / 100) }
        }
        let speed = current ? adjusted(profile["base_speed"], ratio: profile["drive_coefficient"], level: level(drive)) : number(p["base_speed"])
        let stationary = item.id == "SolarSatellite" && item.entry["mobile"] == false
        var rows: [ShipyardFact] = [
            .init(label: "Cargo capacity", value: stationary ? "None" : format(cargo)),
            .init(label: current ? "Effective speed" : "Base speed", value: stationary ? "Stationary" : format(speed)),
            .init(label: "Drive", value: stationary ? "None" : drive.map(DevelopFormat.label) ?? "Unavailable"),
            .init(label: "Fuel per ship", value: stationary ? "None" : format(number(profile["fuel_consumption"])), resource: "deuterium")
        ]
        for (label, field, tech) in [("Attack", "attack_ticks", "WeaponsTechnology"), ("Shield", "shield_ticks", "ShieldingTechnology"), ("Hull", "hull_ticks", "ArmourTechnology")] {
            let amount = current ? adjusted(c[field], ratio: c["technology_bonus"], level: level(tech), exact: true) : number(c[field])
            rows.append(.init(label: label, value: format(amount, scale: 100_000)))
        }
        for (label, field) in [("Rapid fire against", "rapid_fire_against"), ("Rapid fire from", "rapid_fire_from")] {
            let targets = c[field].arrayValue.compactMap { target -> String? in
                guard let name = target["unit"]["id"].stringValue, let factor = target["factor"].stringValue else { return nil }
                return "\(DevelopFormat.label(name)) × \(factor)"
            }
            rows.append(.init(label: label, value: c[field] == .null ? "Unavailable" : targets.isEmpty ? "None" : targets.joined(separator: ", ")))
        }
        return rows
    }

    static func unitCosts(_ item: DevelopmentItem) -> [ShipyardFact] {
        let cost = item.entry["ship_statistics"]["cost"].arrayValue
        return DevelopFormat.resources.enumerated().map { index, resource in
            .init(label: "\(resource.capitalized) cost",
                  value: index < cost.count ? format(number(cost[index])) : "Unavailable", resource: resource)
        }
    }

    static func fieldNote(for id: String) -> String? { notes[id] }

    private static let notes: [String: String] = {
        guard let url = Bundle.main.url(forResource: "catalog-field-notes", withExtension: "json"),
              let data = try? Data(contentsOf: url) else { return [:] }
        return (try? JSONDecoder().decode([String: String].self, from: data)) ?? [:]
    }()
}

struct ShipyardRequirement: Identifiable {
    let id: String
    let item: String
    let area: DevelopmentArea
    let required: Int
    let actual: Int
    let depth: Int

    static func tree(for root: DevelopmentItem, snapshot: DevelopmentSnapshot) -> [Self] {
        let entries = snapshot.view["catalog"].arrayValue.compactMap(DevelopmentItem.init)
        func visit(_ entry: DevelopmentItem, path: [String]) -> [Self] {
            entry.entry["requirements"].arrayValue.flatMap { raw -> [Self] in
                let building = raw["building"].stringValue
                guard let name = building ?? raw["research"].stringValue, !path.contains(name),
                      let needed = raw["level"].intValue else { return [] }
                let area: DevelopmentArea = building == nil ? .research : DevelopmentArea.resourceOrder.contains(name) ? .resources : .facilities
                let next = path + [name]
                let kind = building == nil ? "Research" : "Building"
                let row = Self(id: next.joined(separator: "/"), item: name, area: area, required: needed,
                               actual: snapshot.level(kind: kind, id: name) ?? 0, depth: max(path.count - 1, 0))
                let child = entries.first { $0.id == name && $0.kind == kind }
                return [row] + (child.map { visit($0, path: next) } ?? [])
            }
        }
        return visit(root, path: [root.id])
    }
}
