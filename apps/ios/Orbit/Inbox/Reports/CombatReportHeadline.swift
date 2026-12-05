import SwiftUI

struct CombatReportHeadline: View {
    let lead: CombatReportLead
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(lead.outcome)
                .font(.system(.largeTitle, design: .serif, weight: .semibold))
                .foregroundStyle(color)
                .accessibilityAddTraits(.isHeader)
            if let address = lead.address {
                NavigationLink { GalaxyScreen(coordinates: address.json, kind: lead.kind) } label: {
                    HStack(alignment: .firstTextBaseline, spacing: 7) {
                        Text(lead.target).fontWeight(.semibold)
                        Text(verbatim: address.display).monospacedDigit()
                    }.frame(minHeight: 44)
                }.buttonStyle(.borderless).accessibilityHint("Opens this position in Galaxy")
            } else { Text(lead.target).font(.headline) }
            Text(lead.perspective).font(.subheadline.weight(.semibold))
            if let explanation = lead.explanation { Text(explanation).font(.subheadline) }
            if let returns = lead.returnNote { Text(returns).font(.footnote).foregroundStyle(OrbitPalette.muted).padding(.top, 3) }
        }
        .padding(.vertical, 4)
    }

    private var color: Color {
        switch lead.outcome {
        case "Victory": .mint
        case "Defeat", "Mutual destruction": .pink
        default: OrbitPalette.gold
        }
    }
}

struct BattleResources: View {
    let facts: [ReportFact]
    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .top, spacing: 16) { amounts(horizontal: true) }
            VStack(alignment: .leading, spacing: 10) { amounts(horizontal: false) }
        }.padding(.vertical, 3)
    }
    @ViewBuilder private func amounts(horizontal: Bool) -> some View {
        ForEach(facts.indices, id: \.self) { i in
            if case .resource(let resource, let amount) = facts[i] {
                VStack(alignment: .leading, spacing: 4) {
                    Text(resource.capitalized).font(.caption).foregroundStyle(OrbitPalette.muted)
                    ResourceAmount(resource: resource, amount: amount)
                }.fixedSize(horizontal: horizontal, vertical: true)
                    .accessibilityElement(children: .ignore).accessibilityLabel("\(resource.capitalized) \(amount)")
            }
        }
    }
}
