import SwiftUI

struct SimulationResultScreen: View {
    let result: SimulationResults

    var body: some View {
        List {
            Section {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 20) { outcomes(vertical: false) }
                    VStack(alignment: .leading, spacing: 8) { outcomes(vertical: true) }
                }.padding(.vertical, 6)
                LabeledContent("Average rounds", value: format(result.rounds))
            } header: { Text("\(result.samples.count) simulated battles") }
            .listRowBackground(OrbitPalette.panel)
            ForEach(SimulationSide.allCases, id: \.self) { side in
                let units = result.units(side)
                if !units.isEmpty {
                    Section {
                        ForEach(units) { unit in
                            VStack(alignment: .leading, spacing: 5) {
                                Text(unit.name)
                                Text("\(unit.start.formatted()) start · \(format(unit.remaining)) remaining · \(format(unit.lost)) lost")
                                    .font(.subheadline.monospacedDigit()).foregroundStyle(.secondary)
                            }.padding(.vertical, 2)
                        }
                    } header: { Text("\(side.rawValue) forces") }
                    footer: { Text(side == .attacker ? "Averages include all attacking fleets." : "Averages include all defenders, before defense repairs.") }
                    .listRowBackground(OrbitPalette.panel)
                }
            }
            Section("Cargo and loot") {
                if let potential = result.potential { LabeledContent("Potential loot", value: potential) }
                LabeledContent("Average surviving capacity", value: result.average("surviving_cargo_capacity"))
                if let extra = result.cargoShortfall { LabeledContent("Extra space for full haul", value: extra.formatted()) }
                if !result.raiding { Text("Raiding is disabled in this universe.").foregroundStyle(.secondary) }
                else if !result.hasHaul { Text("Loot estimates require observed resources.").font(.footnote).foregroundStyle(.secondary) }
            }.listRowBackground(OrbitPalette.panel)
            if result.hasHaul {
                Section("Average haul") {
                    resources("estimated_loot")
                    LabeledContent("Total", value: result.haulTotal)
                }.listRowBackground(OrbitPalette.panel)
            }
            Section("Debris") {
                resources("debris")
                LabeledContent("Recyclers", value: result.recyclers ?? "Unavailable")
                LabeledContent("Moon creation", value: result.moon.map { "\(format($0))%" } ?? "Unavailable")
            }.listRowBackground(OrbitPalette.panel)
        }.fleetList().navigationTitle("Simulation results").navigationBarTitleDisplayMode(.inline)
    }

    @ViewBuilder private func outcomes(vertical: Bool) -> some View {
        metric("Attacker wins", result.attackerWins, vertical: vertical)
        metric("Defender wins", result.defenderWins, vertical: vertical)
        metric("Draws", result.draws, vertical: vertical)
    }

    private func metric(_ title: String, _ count: Int, vertical: Bool) -> some View {
        let layout = vertical ? AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: 8)) : AnyLayout(VStackLayout(alignment: .leading, spacing: 4))
        return layout {
            Text(count.formatted()).font(.system(.title, design: .serif, weight: .semibold)).foregroundStyle(OrbitPalette.gold)
            Text(title).font(.subheadline).foregroundStyle(OrbitPalette.muted)
        }.fixedSize(horizontal: true, vertical: false).accessibilityElement(children: .combine)
    }

    private func resources(_ key: String) -> some View {
        ForEach(FleetOrders.resources, id: \.self) { resource in
            LabeledContent(resource.capitalized) {
                ResourceAmount(resource: resource, amount: result.average(key, resource: resource))
            }
        }
    }

    private func format(_ n: Double) -> String { n.formatted(.number.precision(.fractionLength(0...1))) }
}
