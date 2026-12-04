import SwiftUI

struct InboxReportSummary: View {
    let header: JSONValue
    let names: [String: String]
    let viewer: String

    var body: some View {
        let preview = InboxReportPreview(header: header, viewer: viewer, names: names)
        VStack(alignment: .leading, spacing: 4) {
            Text(preview.title).fontWeight(header["read"] == false ? .semibold : .regular).foregroundStyle(.primary)
            if !preview.subtitle.isEmpty { Text(preview.subtitle).font(.subheadline).foregroundStyle(OrbitPalette.muted) }
            ForEach(Array(previewFacts.enumerated()), id: \.offset) { _, fact in
                switch fact {
                case .note(let text): Text(text).font(.caption).foregroundStyle(OrbitPalette.muted)
                case .resources(let label, let value, let debris):
                    VStack(alignment: .leading, spacing: 3) {
                        if !label.isEmpty { Text(label).font(.caption).foregroundStyle(OrbitPalette.muted) }
                        ViewThatFits(in: .horizontal) {
                            HStack(spacing: 8) { amounts(value, debris: debris) }
                            VStack(alignment: .leading, spacing: 2) { amounts(value, debris: debris) }
                        }.font(.caption)
                    }
                }
            }
        }.accessibilityElement(children: .combine)
    }

    @ViewBuilder private func amounts(_ value: JSONValue, debris: Bool) -> some View {
        ForEach(FleetOrders.resources.filter { !debris || $0 != "deuterium" || (value[$0] != "0" && value[$0] != .null) }, id: \.self) {
            ResourceAmount(resource: $0, amount: ReportObservation.count(value[$0], scale: 6))
        }
    }
    private enum Fact {
        case note(String), resources(String, JSONValue, Bool)
    }
    private var previewFacts: [Fact] {
        let p = header["preview"]
        func fleet(_ key: String) -> [Fact] {
            let ships = p[key].arrayValue
            guard !ships.isEmpty else { return [] }
            let first = ships.prefix(2).map { "\(ReportObservation.count($0["count"])) \(ReportObservation.name($0["ship_type"]))" }
            return [.note((first + (ships.count > 2 ? ["+\(ships.count - 2) types"] : [])).joined(separator: " · "))]
        }
        var facts: [Fact] = []
        switch p["kind"] {
        case "Espionage":
            if p["resources"]["visibility"] == "Known" { facts.append(.resources("", p["resources"]["value"], false)) }
        case "Delivered", "Recalled", "Returned", "MissionFailed", "Deployed":
            facts += fleet("ships")
            if p["cargo"] != .null { facts.append(ReportObservation.positive(p["cargo"]) ? .resources("Cargo", p["cargo"], false) : .note("No cargo")) }
        case "Harvested":
            facts += fleet("ships")
            facts.append(p["harvested"] == .null ? .note("Harvested amount unavailable") : .resources("Harvested", p["harvested"], true))
        case "SiteEncounter", "Combat":
            if p["moon_destruction"] != .null {
                facts.append(.note((p["moon_destruction"]["moon_destroyed"] == true ? "Moon destroyed" : "Moon survived") + " · " +
                                   (p["moon_destruction"]["fleet_lost"] == true ? "Attacking fleet lost" : "Attacking fleet escaped")))
            }
            if ReportObservation.positive(p["loot"]) { facts.append(.resources("Loot", p["loot"], false)) }
            if ReportObservation.positive(p["debris"]) { facts.append(.resources(p["kind"] == "SiteEncounter" ? "Debris · unavailable for collection" : "Debris", p["debris"], true)) }
        case "ContactLost":
            facts += fleet("own_lost_ships")
            if ReportObservation.positive(p["own_cargo_loss"]) { facts.append(.resources("Cargo lost", p["own_cargo_loss"], false)) }
        case "Phalanx":
            facts.append(.resources("Scan cost", ["metal":"0","crystal":"0","deuterium":p["cost"]], false))
        case "SpyContact":
            if let detected = p["detected"].boolValue { facts.append(.note(detected ? "Detected" : "Undetected")) }
        case "MissileImpact":
            if p["outcome"] == "NoTarget" { facts.append(.note("Target unavailable")) }
            else {
                facts.append(.note("\(ReportObservation.count(p["intercepted"])) intercepted · \(ReportObservation.count(p["penetrating"])) penetrated"))
                if p["destroyed"] != .null, let sum = ReportInteger.total(p["destroyed"].objectValue.values.map(\.stringValue)) {
                    facts.append(.note("\(ReportObservation.count(.string(sum))) defenses destroyed"))
                }
            }
        case "MoonDestroyed", "MoonCreated": facts.append(.note("\(ReportObservation.count(p["diameter_km"])) km diameter"))
        case "MoonFleetRedirected", "MoonTargetLost": facts.append(.note(ReportObservation.name(p["mission"])))
        default: break
        }
        return facts
    }
}
