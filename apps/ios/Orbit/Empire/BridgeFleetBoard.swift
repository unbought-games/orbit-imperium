import SwiftUI

struct EmpireFleetBoard: View {
    @EnvironmentObject private var game: GameStore

    var body: some View {
        let flights = EmpireTraffic.movements(in: game.overview)
        let threats = flights.filter(\.hostile).count
        let available = EmpireTraffic.enabled("Transport", in: game.overview)
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("Fleet movements").font(.title3.weight(.semibold)).accessibilityAddTraits(.isHeader)
                Spacer()
                Text(flights.count.formatted()).font(.title3.monospacedDigit()).foregroundStyle(OrbitPalette.ice)
                    .accessibilityLabel("\(flights.count) movements")
            }

            VStack(alignment: .leading, spacing: 0) {
                Label {
                    if !available { Text("Fleet missions unavailable in this universe") }
                    else if threats == 0 { Text("No incoming hostile fleets detected") }
                    else { Text("\(threats) incoming hostile \(threats == 1 ? "flight" : "flights")") }
                } icon: {
                    Image(systemName: threats > 0 ? "exclamationmark.shield.fill" : "shield")
                }
                .font(.footnote.weight(.medium))
                .foregroundStyle(threats > 0 ? Color.orange : OrbitPalette.muted)
                .padding(.bottom, 10)

                Divider()
                if flights.isEmpty {
                    Label("The lanes are quiet.", systemImage: "dot.radiowaves.left.and.right")
                        .font(.system(.body, design: .serif)).padding(.vertical, 14)
                } else {
                    ForEach(flights) { flight in
                        BridgeFlight(flight: flight)
                        Divider()
                    }
                }
                if available {
                    NavigationLink {
                        FleetsScreen()
                    } label: {
                        HStack {
                            Text("Fleet command")
                            Spacer()
                            Image(systemName: "arrow.right")
                        }.font(.subheadline.weight(.semibold)).frame(minHeight: 44).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain).foregroundStyle(OrbitPalette.ice)
                }
            }.developPanel()
        }
    }
}

struct EmpireBodyTraffic: View {
    @EnvironmentObject private var game: GameStore
    let bodyID: String
    @State private var expanded = false

    var body: some View {
        let flights = EmpireTraffic.movements(in: game.overview).filter {
            $0.outboundBodyID == bodyID || $0.destination.bodyID == bodyID
        }
        let inbound = flights.filter { $0.destination.bodyID == bodyID }.count
        let outbound = flights.filter { $0.outboundBodyID == bodyID }.count
        DisclosureGroup(isExpanded: $expanded) {
            if flights.isEmpty {
                Text("No active fleets.").font(.subheadline).foregroundStyle(OrbitPalette.muted)
                    .frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 10)
            } else {
                ForEach(flights) { flight in
                    Divider()
                    BridgeFlight(flight: flight)
                }
            }
        } label: {
            ViewThatFits(in: .horizontal) {
                HStack {
                    Text("Fleet traffic").fontWeight(.medium)
                    Spacer(minLength: 8)
                    trafficCounts(inbound, outbound)
                }
                VStack(alignment: .leading) { Text("Fleet traffic").fontWeight(.medium); trafficCounts(inbound, outbound) }
            }
            .frame(minHeight: 44)
        }.tint(OrbitPalette.ice)
    }

    private func trafficCounts(_ incoming: Int, _ outgoing: Int) -> some View {
        Text("\(incoming) in · \(outgoing) out").font(.subheadline.monospacedDigit()).foregroundStyle(OrbitPalette.muted)
            .fixedSize(horizontal: true, vertical: false)
            .accessibilityLabel("\(incoming) inbound, \(outgoing) outbound")
    }
}

private struct BridgeFlight: View {
    @EnvironmentObject private var game: GameStore
    let flight: EmpireMovement
    @State private var manifest = false
    private var color: Color { flight.hostile ? .orange : OrbitPalette.ice }
    private var title: String {
        flight.record["attack_group"] != .null && flight.source == .incoming ? "Alliance attack" : flight.mission
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            heading
            BridgeFlightRoute(flight: flight, tint: color)
            if let sender = flight.sender {
                let name = game.overview["player_names"][sender].stringValue ?? "Commander"
                NavigationLink {
                    ReportPlayerProfile(playerID: sender, name: name, alliance: .null, sourceOverride: ["type":"Incoming"])
                } label: {
                    Text("From \(name)").frame(minHeight: 44)
                }.font(.subheadline).foregroundStyle(OrbitPalette.ice)
            }
            if flight.source == .own {
                BridgeCargo(cargo: flight.record["cargo"])
            }
            if flight.source == .missile {
                Text("\(flight.record["count"].stringValue ?? "—") interplanetary missiles")
                if !flight.hostile { Text("Cannot be recalled.").foregroundStyle(OrbitPalette.muted) }
                exactDeadline
                if !flight.hostile && EmpireTraffic.enabled("Transport", in: game.overview) {
                    NavigationLink("Missile flight details") { BridgeMissileDetail(id: flight.id) }
                        .frame(minHeight: 44)
                }
            } else {
                if manifest {
                    VStack(alignment: .leading, spacing: 7) { composition; exactDeadline }
                        .padding(.vertical, 6).font(.subheadline)
                }
                if flight.record["attack_group"] != .null && flight.source == .own {
                    Label("Alliance attack · shared arrival", systemImage: "person.3").font(.footnote)
                }
                if flight.source == .own {
                    BridgeCreateGroup(fleet: flight.record)
                }
                if flight.source == .own && flight.record["can_recall"] == true && EmpireTraffic.enabled("Transport", in: game.overview) {
                    NavigationLink {
                        FleetDetail(id: flight.id, reviewRecall: true)
                    } label: {
                        Label("Review recall", systemImage: "arrow.uturn.backward")
                            .font(.subheadline.weight(.medium)).frame(minHeight: 44)
                    }
                }
            }
        }
        .font(.subheadline)
        .tint(OrbitPalette.ice).frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 10)
    }

    private var heading: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 8) {
                missionTitle.fixedSize()
                Spacer(minLength: 4)
                manifestButton.fixedSize()
            }
            VStack(alignment: .leading, spacing: 2) { missionTitle; manifestButton }
        }
    }

    @ViewBuilder private var missionTitle: some View {
        let content = VStack(alignment: .leading, spacing: 2) {
            Text(title).font(.headline)
            leg
        }.frame(minHeight: 44)
        if flight.source == .own && EmpireTraffic.enabled("Transport", in: game.overview) {
            NavigationLink { FleetDetail(id: flight.id) } label: { content }
            .foregroundStyle(OrbitPalette.ice)
            .accessibilityLabel("View \(title) \(flight.leg.lowercased()) flight")
        } else { content }
    }

    @ViewBuilder private var manifestButton: some View {
        if flight.source != .missile {
            Button { manifest.toggle() } label: {
                HStack(spacing: 5) {
                    Text(shipCount)
                    Image(systemName: manifest ? "chevron.up" : "chevron.down").font(.caption2.weight(.semibold))
                }.font(.subheadline.weight(.medium)).frame(minHeight: 44)
            }.accessibilityLabel("\(title) ship composition, \(shipCount)")
             .accessibilityValue(manifest ? "Expanded" : "Collapsed")
        }
    }

    private var leg: some View {
        Text(flight.hostile ? "Incoming · Hostile" : flight.leg).font(.caption.weight(.semibold)).foregroundStyle(color)
    }

    private var shipCount: String {
        let count: Decimal?
        if flight.source == .own {
            count = flight.record["ships"].arrayValue.reduce(Decimal.zero) { $0 + (ColonyResourceReading.number($1["count"]) ?? 0) }
        } else {
            count = ColonyResourceReading.number(flight.record["ships"]["total"])
        }
        guard let count else { return "Ship composition unknown" }
        return "\(count.formatted()) \(count == 1 ? "ship" : "ships")"
    }

    @ViewBuilder private var composition: some View {
        let intel = flight.record["ships"]
        if flight.source == .own { FleetShipRows(stacks: intel.arrayValue) }
        else {
            switch intel["visibility"].stringValue {
            case "Exact": FleetShipRows(stacks: intel["ships"].arrayValue)
            case "Types": Text(intel["types"].arrayValue.compactMap(\.stringValue).map(FleetOrders.name).joined(separator: ", "))
            case "Total": Text("Ship types unknown")
            default: Text("Ship composition unknown")
            }
        }
    }

    @ViewBuilder private var exactDeadline: some View {
        if let due = flight.due {
            LabeledContent(flight.deadlineLabel, value: due.formatted(date: .abbreviated, time: .standard))
                .font(.footnote).foregroundStyle(OrbitPalette.muted)
        }
    }
}

private struct BridgeCargo: View {
    let cargo: JSONValue

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) { Text("Cargo"); amounts }.fixedSize(horizontal: true, vertical: false)
            VStack(alignment: .leading, spacing: 4) { Text("Cargo"); amounts }
        }.font(.footnote).foregroundStyle(OrbitPalette.muted)
    }

    @ViewBuilder private var amounts: some View {
        if cargo == .null { Text("Unavailable") }
        else {
            ForEach(FleetOrders.resources, id: \.self) { resource in
                ResourceAmount(resource: resource, amount: ColonyResourceReading.whole(ColonyResourceReading.number(cargo[resource])))
            }
        }
    }
}
