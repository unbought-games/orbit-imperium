import SwiftUI

struct ColonyHeader<Trailing: View>: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var singleRowWidth = 600.0
    var shipyard = false
    let openDevelopment: (ColonyResource) -> Void
    @ViewBuilder let trailing: Trailing

    var body: some View {
        VStack(spacing: 0) {
            if shipyard && !typeSize.isAccessibilitySize {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 2) {
                        ColonyPicker(shipyard: true).fixedSize(horizontal: true, vertical: false)
                        Spacer(minLength: 0)
                        ForEach(ColonyResource.allCases) { resource in
                            ColonyResourceButton(resource: resource, openDevelopment: openDevelopment, compact: true)
                                .fixedSize(horizontal: true, vertical: false)
                        }
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        ColonyPicker(shipyard: true)
                        resourceRow(ColonyResource.allCases)
                    }
                }
                .padding(.horizontal, 12).padding(.vertical, 4)
                .clearingWindowControls()
            } else { controls }
            Divider()
            if game.pendingCommand {
                HStack {
                    ProgressView().controlSize(.small)
                    Text(game.pendingStatus).font(.footnote)
                    Spacer()
                    Button("Check now") { Task { await game.reconcile() } }
                        .font(.footnote).frame(minHeight: 44).disabled(game.isSubmitting)
                }.padding(.horizontal, 16).background(OrbitPalette.panel)
            }
        }
        .background(OrbitPalette.background)
        .accessibilityElement(children: .contain)
    }

    private var controls: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) {
                ColonyPicker().frame(minWidth: 150, maxWidth: 240)
                Spacer(minLength: 0)
                resourceRow(ColonyResource.allCases).frame(maxWidth: 680)
                trailing
            }.frame(minWidth: singleRowWidth).clearingWindowControls()
            VStack(spacing: 2) {
                HStack {
                    ColonyPicker().frame(maxWidth: typeSize.isAccessibilitySize ? .infinity : 240)
                    Spacer(minLength: 6)
                    trailing
                }.clearingWindowControls()
                ViewThatFits(in: .horizontal) {
                    resourceRow(ColonyResource.allCases)
                    VStack(spacing: 0) {
                        resourceRow([.metal, .crystal])
                        resourceRow([.deuterium, .energy])
                    }
                }
            }
        }
        .padding(.horizontal, 12).padding(.vertical, 4)
    }

    private func resourceRow(_ items: [ColonyResource]) -> some View {
        HStack(spacing: 0) {
            ForEach(items) { resource in
                ColonyResourceButton(resource: resource, openDevelopment: openDevelopment)
            }
        }
    }
}

private struct ColonyResourceButton: View {
    @EnvironmentObject private var game: GameStore
    @State private var showing = false
    let resource: ColonyResource
    let openDevelopment: (ColonyResource) -> Void

    var compact = false

    var body: some View {
        let snapshot = DevelopmentSnapshot(view: game.overview, body: game.selectedBody)
        let reading = ColonyResourceReading(resource, body: snapshot.body, production: snapshot.production)
        return Button { showing = true } label: {
            let layout = compact ? AnyLayout(VStackLayout(spacing: 0)) : AnyLayout(HStackLayout(spacing: 5))
            layout {
                Image(resource.name).resizable().scaledToFit().frame(width: compact ? 19 : 23, height: compact ? 19 : 23)
                Text(verbatim: ColonyResourceReading.compact(reading.amount))
                    .font(compact ? .caption.weight(.semibold) : .body.weight(.semibold)).monospacedDigit()
                    .foregroundStyle(reading.shortfall ? Color.red : reading.storageFull ? OrbitPalette.gold : Color.primary)
            }
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, 3).frame(minWidth: 44, maxWidth: .infinity, minHeight: 44)
            .background(showing ? OrbitPalette.ice.opacity(0.1) : .clear, in: RoundedRectangle(cornerRadius: 5))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(resource.name)
        .accessibilityValue(ColonyResourceReading.whole(reading.amount))
        .popover(isPresented: $showing, attachmentAnchor: .rect(.bounds), arrowEdge: .top) {
            ViewThatFits(in: .vertical) {
                detail(reading, snapshot: snapshot).fixedSize(horizontal: false, vertical: true)
                ScrollView { detail(reading, snapshot: snapshot) }
            }
            .presentationCompactAdaptation(.popover)
            .presentationBackground(OrbitPalette.panel)
        }
    }

    private func detail(_ reading: ColonyResourceReading, snapshot: DevelopmentSnapshot) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(resource.name).font(.headline).foregroundStyle(OrbitPalette.ice)
            Divider()
            if resource == .energy {
                quantity("Balance", reading.amount)
                quantity("Supply", reading.supply)
                quantity("Demand", reading.demand)
                if let utilization = reading.utilization {
                    Text("\(ColonyResourceReading.whole(utilization, divisor: 10_000))% utilization")
                }
                if reading.shortfall { Text("Energy shortfall").foregroundStyle(.red) }
                if snapshot.body["kind"] == "Planet" && snapshot.production != .null {
                    developmentLink("Production settings")
                }
            } else {
                quantity("Available", reading.amount)
                quantity("Capacity", reading.capacity)
                let title = resource == .deuterium ? "Net production" : "Production"
                if let rate = reading.rate {
                    quantity(title, rate, prefix: rate > 0 ? "+" : "", suffix: " / hour")
                } else {
                    LabeledContent(title, value: "Flow unavailable")
                }
                if reading.storageFull {
                    if snapshot.catalog(.resources).contains(where: { $0.id == resource.storageBuilding && $0.entry["enabled"] == true && $0.supports(snapshot.body) }) {
                        developmentLink("Storage full")
                    } else {
                        Text("Storage full").foregroundStyle(OrbitPalette.gold)
                    }
                }
            }
        }
        .font(.subheadline).padding(16).frame(idealWidth: 280)
    }

    private func quantity(_ title: String, _ amount: Decimal?, prefix: String = "", suffix: String = "") -> some View {
        let value = ResourceAmount(resource: resource.rawValue, amount: prefix + ColonyResourceReading.whole(amount) + suffix)
            .fontWeight(.semibold).foregroundStyle(.primary)
        return ViewThatFits(in: .horizontal) {
            HStack(spacing: 6) { Text(title); value }.fixedSize(horizontal: true, vertical: false)
            VStack(alignment: .leading, spacing: 2) { Text(title); value }
        }
    }

    private func developmentLink(_ label: String) -> some View {
        Button {
            showing = false
            openDevelopment(resource)
        } label: {
            Text(label).underline().foregroundStyle(OrbitPalette.gold)
                .frame(minHeight: 44)
        }
    }
}

private extension View {
    @ViewBuilder func clearingWindowControls() -> some View {
        if #available(iOS 26, *) {
            containerCornerOffset(.horizontal, sizeToFit: true)
        } else {
            self
        }
    }
}
