import SwiftUI

struct ShipyardDossier: View {
    let item: DevelopmentItem
    let snapshot: DevelopmentSnapshot

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ShipyardDisclosure("Technical data") {
                if let note = ShipyardFacts.fieldNote(for: item.id) {
                    Text(note).font(.system(.body, design: .serif))
                        .foregroundStyle(OrbitPalette.muted).padding(.bottom, 6)
                }
                Text("Base values per ship, before research.")
                    .font(.caption).foregroundStyle(OrbitPalette.muted)
                ForEach(ShipyardFacts.rows(for: item, research: [], current: false)) { fact in
                    ShipyardValueRow(fact.label) { factValue(fact) }
                }
                let p = item.entry["ship_statistics"]["propulsion"]
                ForEach(["impulse_upgrade", "hyperspace_upgrade"], id: \.self) { key in
                    if let minimum = p[key]["minimum_level"].intValue {
                        Text("\(key == "impulse_upgrade" ? "Impulse Drive" : "Hyperspace Drive") level \(minimum)")
                            .font(.headline).padding(.top, 6)
                        ShipyardValueRow("New base speed") { Text(DevelopFormat.amount(p[key]["base_speed"].stringValue, micro: false)) }
                        ShipyardValueRow("New base fuel") {
                            ResourceAmount(resource: "deuterium", amount: DevelopFormat.amount(p[key]["fuel_consumption"].stringValue, micro: false))
                        }
                    }
                }
                ForEach(Array(item.entry["technical_data"]["facts"].arrayValue.enumerated()), id: \.offset) { _, fact in
                    if let label = fact["label"].stringValue, let value = fact["value"].stringValue {
                        Text(label).font(.headline)
                        Text(value).font(.subheadline).foregroundStyle(OrbitPalette.muted)
                    }
                }
            }
            ShipyardDisclosure("Technology tree") {
                let tree = ShipyardRequirement.tree(for: item, snapshot: snapshot)
                if tree.isEmpty { Text("No prerequisites.").font(.subheadline) }
                ForEach(tree) { row in
                    NavigationLink {
                        DevelopmentOrder(area: row.area, itemID: row.item)
                            .id("\(row.id)/\(snapshot.body["id"].stringValue ?? "")")
                            .toolbar(.visible, for: .navigationBar)
                    } label: {
                        HStack(alignment: .center, spacing: 8) {
                            Image(systemName: row.actual >= row.required ? "checkmark" : "lock")
                                .foregroundStyle(row.actual >= row.required ? OrbitPalette.ice : OrbitPalette.gold)
                            Text(DevelopFormat.label(row.item))
                            Spacer(minLength: 4)
                            Text("\(row.actual) / \(row.required)").monospacedDigit()
                            Image(systemName: "chevron.right").font(.caption)
                        }
                        .font(.subheadline).frame(minHeight: 44)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain).padding(.leading, CGFloat(min(row.depth, 3) * 9))
                    .accessibilityLabel("\(DevelopFormat.label(row.item)), level \(row.actual) of \(row.required)")
                }
            }
            ShipyardDisclosure("Compare ships") {
                ShipyardComparison(item: item, snapshot: snapshot)
            }
        }
    }
}

struct ShipyardDisclosure<Content: View>: View {
    @State private var open = false
    private let title: String
    @ViewBuilder private let contents: () -> Content

    init(_ title: String, @ViewBuilder contents: @escaping () -> Content) {
        self.title = title
        self.contents = contents
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Divider().overlay(OrbitPalette.gold.opacity(0.32))
            Button { open.toggle() } label: {
                HStack {
                    Text(title).font(.system(.headline, design: .serif))
                    Spacer()
                    Image(systemName: open ? "minus" : "plus").font(.caption)
                }.frame(minHeight: 44).contentShape(Rectangle())
            }
            .buttonStyle(.plain).foregroundStyle(OrbitPalette.ice)
            .accessibilityValue(open ? "Expanded" : "Collapsed")
            if open {
                VStack(alignment: .leading, spacing: 2) { contents() }
                    .padding(.bottom, 10)
            }
        }
    }
}

private struct ShipyardComparison: View {
    let item: DevelopmentItem
    let snapshot: DevelopmentSnapshot
    @State private var selection: Set<String>
    @State private var current = true

    init(item: DevelopmentItem, snapshot: DevelopmentSnapshot) {
        self.item = item
        self.snapshot = snapshot
        let alternate = item.id == "HeavyFighter" ? "LightFighter" : "HeavyFighter"
        _selection = State(initialValue: [item.id, alternate])
    }

    var body: some View {
        let ships = ShipyardHullGroup.ordered(snapshot.catalog(.shipyard)).filter { $0.entry["enabled"] == true }
        VStack(alignment: .leading, spacing: 9) {
            ScrollView(.horizontal) {
                HStack(spacing: 5) {
                    ForEach(ships) { ship in
                        let selected = selection.contains(ship.id)
                        Button {
                            if selected { selection.remove(ship.id) } else { selection.insert(ship.id) }
                        } label: {
                            HStack(spacing: 4) {
                                if selected { Image(systemName: "checkmark") }
                                Text(ship.name)
                            }
                        }
                        .buttonStyle(ShipyardButtonStyle())
                        .accessibilityAddTraits(selected ? .isSelected : [])
                    }
                }
            }
            HStack {
                ForEach([false, true], id: \.self) { mode in
                    Button {
                        current = mode
                    } label: {
                        Text(mode ? "My current stats" : "Base stats")
                            .foregroundStyle(current == mode ? OrbitPalette.gold : OrbitPalette.muted)
                            .font(.subheadline.weight(current == mode ? .bold : .regular))
                            .frame(minHeight: 44)
                    }
                    .buttonStyle(.plain).accessibilityAddTraits(current == mode ? .isSelected : [])
                }
            }
            let selected = ships.filter { selection.contains($0.id) }
            if selected.isEmpty { Text("Select a ship to compare.").font(.subheadline) }
            else {
                ScrollView(.horizontal) {
                    HStack(alignment: .top, spacing: 12) {
                        ForEach(selected) { ship in
                            let rows = ShipyardFacts.unitCosts(ship) + ShipyardFacts.rows(for: ship, research: snapshot.view["research"].arrayValue, current: current)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(ship.name).font(.system(.headline, design: .serif)).foregroundStyle(OrbitPalette.gold)
                                ForEach(rows) { fact in
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(fact.label).font(.caption).foregroundStyle(OrbitPalette.muted)
                                        factValue(fact).font(.subheadline.monospacedDigit())
                                    }
                                    .frame(minHeight: 40, alignment: .topLeading).accessibilityElement(children: .combine)
                                }
                            }.frame(width: 180, alignment: .leading)
                        }
                    }
                }
            }
        }
    }
}

@ViewBuilder private func factValue(_ fact: ShipyardFact) -> some View {
    if let resource = fact.resource { ResourceAmount(resource: resource, amount: fact.value) }
    else { Text(fact.value) }
}
