import SwiftUI

struct WorldBalances: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dynamicTypeSize) private var typeSize
    let colony: JSONValue
    private let resources: [ColonyResource] = [.metal, .crystal, .deuterium]

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { _ in
            let stock = EmpireWorldStock(overview: game.overview, body: colony, at: Int(game.serverNow.timeIntervalSince1970 * 1_000))
            ViewThatFits(in: .horizontal) {
                if !typeSize.isAccessibilitySize {
                    Grid(horizontalSpacing: 12, verticalSpacing: 3) {
                        GridRow(alignment: .firstTextBaseline) {
                            Text("Stores").frame(maxWidth: .infinity, alignment: .leading).gridColumnAlignment(.leading)
                            Text("Capacity").frame(maxWidth: .infinity, alignment: .trailing).gridColumnAlignment(.trailing)
                            Text("Per hour").frame(maxWidth: .infinity, alignment: .trailing).gridColumnAlignment(.trailing)
                        }.font(.caption).foregroundStyle(OrbitPalette.muted).accessibilityHidden(true)
                        ForEach(resources) { resource in
                            let balance = WorldBalance(resource: resource, stock: stock)
                            GridRow {
                                Text(resource.name).font(.caption).foregroundStyle(OrbitPalette.muted)
                                    .padding(.top, 5).accessibilityHidden(true)
                            }
                            GridRow(alignment: .firstTextBaseline) {
                                ResourceAmount(resource: resource.rawValue, amount: balance.amount)
                                    .fontWeight(.semibold).fixedSize(horizontal: true, vertical: false)
                                    .accessibilityElement(children: .ignore)
                                    .accessibilityLabel(balance.description)
                                number(balance.capacity).accessibilityHidden(true)
                                number(balance.rate).accessibilityHidden(true)
                            }
                            GridRow { fill(balance).accessibilityHidden(true) }
                        }
                    }
                }
                VStack(alignment: .leading, spacing: 10) {
                    ForEach(resources) { resource in
                        let balance = WorldBalance(resource: resource, stock: stock)
                        VStack(alignment: .leading, spacing: 4) {
                            stored(balance)
                            LabeledContent("Capacity", value: balance.capacity)
                            LabeledContent("Per hour", value: balance.rate)
                        }.accessibilityElement(children: .ignore).accessibilityLabel(balance.description)
                    }
                }
            }.font(.subheadline).frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func number(_ value: String) -> some View {
        Text(verbatim: value).monospacedDigit().fixedSize(horizontal: true, vertical: false)
    }

    private func stored(_ balance: WorldBalance) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(balance.resource.name).font(.caption).foregroundStyle(OrbitPalette.muted)
            ResourceAmount(resource: balance.resource.rawValue, amount: balance.amount)
                .fontWeight(.semibold)
            fill(balance)
        }
    }

    @ViewBuilder private func fill(_ balance: WorldBalance) -> some View {
        if let percent = balance.percent {
            HStack(spacing: 6) {
                ProgressView(value: Double(percent), total: 100)
                    .tint(percent >= 100 ? OrbitPalette.gold : OrbitPalette.ice)
                    .frame(width: 28)
                Text(verbatim: balance.fill)
            }.font(.caption2).foregroundStyle(percent >= 100 ? OrbitPalette.gold : OrbitPalette.muted)
        }
    }
}

struct WorldBalance {
    let resource: ColonyResource
    let amount: String
    let capacity: String
    let rate: String
    let percent: Int?
    var fill: String { percent.map { $0 >= 100 ? "Storage full" : "\($0)% full" } ?? "" }
    var description: String { "\(resource.name) \(amount), \(fill), capacity \(capacity), per hour \(rate)" }

    init(resource: ColonyResource, stock: EmpireWorldStock) {
        self.resource = resource
        let reading = ColonyResourceReading(resource, body: stock.body, production: stock.production)
        let projected = stock.amount(resource)
        amount = ColonyResourceReading.whole(projected)
        capacity = ColonyResourceReading.whole(reading.capacity)
        if let value = projected, let limit = reading.capacity, limit > 0 {
            var ratio = min(100, max(0, value * 100 / limit))
            var whole = Decimal.zero
            NSDecimalRound(&whole, &ratio, 0, .down)
            percent = NSDecimalNumber(decimal: whole).intValue
        } else { percent = nil }
        var effective = reading.rate
        if let hourly = effective, let value = projected {
            if hourly < 0 && value <= 0 { effective = 0 }
            if hourly > 0, let capacity = reading.capacity, value >= capacity { effective = 0 }
        }
        rate = ColonyResourceReading.whole(effective)
    }
}

struct WorldInventory: View {
    let colony: JSONValue
    let ships: Bool
    @State private var expanded = false

    var body: some View {
        let kind: JSONValue = ships ? "Ship" : "Defense"
        let items = colony["inventories"].arrayValue.filter {
            $0["item"]["kind"] == kind && (ColonyResourceReading.number($0["count"]) ?? 0) > 0
        }
        let total = items.reduce(Decimal.zero) { $0 + (ColonyResourceReading.number($1["count"]) ?? 0) }
        DisclosureGroup(isExpanded: $expanded) {
            VStack(alignment: .leading, spacing: 8) {
                if items.isEmpty {
                    Text(ships ? "No ships stationed here." : "No defenses stationed here.")
                        .foregroundStyle(OrbitPalette.muted)
                }
                ForEach(items, id: \.worldItemID) { item in
                    LabeledContent(DevelopFormat.label(item.worldItemID),
                                   value: DevelopFormat.amount(item["count"].stringValue, micro: false))
                }
            }.font(.subheadline).frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 10)
        } label: {
            HStack(spacing: 8) {
                Label(ships ? "Orbital fleet" : "Planetary defenses", systemImage: ships ? "airplane" : "shield")
                Spacer(minLength: 2)
                Text(verbatim: ColonyResourceReading.whole(total, divisor: 1)).monospacedDigit().foregroundStyle(OrbitPalette.muted)
            }.font(.subheadline.weight(.medium)).foregroundStyle(.primary).frame(minHeight: 44)
        }
    }
}

private extension JSONValue {
    var worldItemID: String { self["item"]["id"].stringValue ?? "" }
}
