import SwiftUI

struct ShipyardInventory {
    let stationed: String
    let inFlight: String?
    let onOrder: String

    init(item: DevelopmentItem, snapshot: DevelopmentSnapshot) {
        let key = item.entry["key"]
        let origin = snapshot.body["id"]
        let inventory = snapshot.body["inventories"].arrayValue.first { $0["item"] == key }
        stationed = DevelopFormat.amount(inventory?["count"].stringValue ?? "0", micro: false)
        let queued = snapshot.view["progression"]["manufacturing"].arrayValue.filter {
            $0["body"] == origin && $0["item"] == key
        }
        onOrder = Self.count(queued, "remaining")
        if item.entry["mobile"] == true, case .array(let fleets) = snapshot.view["missions"]["fleets"] {
            let ships = fleets.filter { $0["intent"]["origin"] == origin }.flatMap { $0["ships"].arrayValue }
            inFlight = Self.count(ships.filter { $0["ship_type"] == key["id"] }, "count")
        } else {
            inFlight = nil
        }
    }

    private static func count(_ records: [JSONValue], _ key: String) -> String {
        let amounts = records.compactMap { ColonyResourceReading.number($0[key]) }
        guard amounts.count == records.count else { return "—" }
        return amounts.reduce(Decimal.zero, +).formatted(.number.precision(.fractionLength(0)))
    }
}

struct ShipyardMaterialBalance: Identifiable {
    let id: String
    let available: Decimal
    let required: Decimal
    var after: Decimal { available - required }

    init?(resource: String, paid: JSONValue, body: JSONValue) {
        guard let available = ColonyResourceReading.number(body["amounts"][resource]),
              let required = ColonyResourceReading.number(paid[resource]) else { return nil }
        id = resource
        self.available = available
        self.required = required
    }

    static func formatted(_ micro: Decimal) -> String {
        (micro / 1_000_000).formatted(.number.precision(.fractionLength(0...6)))
    }
}

struct ShipyardOrderTerms: View {
    @EnvironmentObject private var game: GameStore
    let quote: DevelopmentQuote?
    let snapshot: DevelopmentSnapshot

    var body: some View {
        ShipyardDisclosure("Order terms") {
            Text("Orders are prepaid. Ships and defenses share one queue. Placed orders cannot be cancelled, paused, or reordered.")
                .font(.subheadline).foregroundStyle(OrbitPalette.muted)
                .padding(.bottom, 5)
            if let quote, quote.terms["type"] == "Manufacture" {
                if let unit = quote.terms["unit_duration_ms"].intValue {
                    ShipyardValueRow("Time per ship") { Text(DevelopFormat.duration(unit)) }
                }
                if let start = quote.reply["estimates"]["first_start_at"].intValue {
                    TimelineView(.periodic(from: .now, by: 1)) { _ in
                        let remaining = start - Int(game.serverNow.timeIntervalSince1970 * 1_000)
                        ShipyardValueRow("Estimated start") {
                            Text(remaining > 0 ? "In \(DevelopFormat.duration(remaining))" : "Now")
                        }
                    }
                }
                ForEach(DevelopFormat.resources, id: \.self) { key in
                    if let balance = ShipyardMaterialBalance(resource: key, paid: quote.terms["paid"], body: snapshot.body) {
                        VStack(alignment: .leading, spacing: 0) {
                            Divider().overlay(OrbitPalette.ice.opacity(0.28))
                            Text(key.capitalized).font(.subheadline.weight(.semibold)).padding(.top, 6)
                            if quote.terms["quantity"] != "1", let unit = quote.terms["unit_cost"][key].stringValue {
                                ShipyardValueRow("Cost per ship") {
                                    ResourceAmount(resource: key, amount: DevelopFormat.amount(unit, exact: true))
                                }
                            }
                            ShipyardValueRow("Available") {
                                ResourceAmount(resource: key, amount: ShipyardMaterialBalance.formatted(balance.available))
                            }
                            ShipyardValueRow(balance.after < 0 ? "Still needed" : "After spending") {
                                ResourceAmount(resource: key, amount: ShipyardMaterialBalance.formatted(abs(balance.after)))
                            }
                        }
                    }
                }
            }
        }
    }
}
