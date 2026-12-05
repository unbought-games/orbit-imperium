import SwiftUI

struct EmpireWealthLedger: View {
    @EnvironmentObject private var game: GameStore
    @ScaledMetric(relativeTo: .body) private var columnWidth = 200.0

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            TimelineView(.periodic(from: .now, by: 1)) { _ in
                let readings = EmpireResourceWealth.readings(in: game.overview, at: Int(game.serverNow.timeIntervalSince1970 * 1000))
                let widestTotal = readings.map { ColonyResourceReading.whole($0.total) }.max { $0.count < $1.count } ?? ""
                let widestBalance = readings.flatMap { [$0.worlds, $0.inFlight] }
                    .map { ColonyResourceReading.whole($0) }.max { $0.count < $1.count } ?? ""
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .top, spacing: 16) {
                        ForEach(readings) { reading in
                            if reading.id != readings.first?.id { Divider() }
                            WealthEntry(reading: reading, widestBalance: widestBalance, widestTotal: widestTotal, wide: true)
                                .frame(minWidth: columnWidth, maxWidth: .infinity, alignment: .leading)
                        }
                    }
                    VStack(spacing: 10) {
                        ForEach(readings) { reading in
                            if reading.id != readings.first?.id { Divider() }
                            WealthEntry(reading: reading, widestBalance: widestBalance, widestTotal: widestTotal, wide: false)
                        }
                    }
                }
                .developPanel()
            }
        }
    }
}

private struct WealthEntry: View {
    let reading: EmpireResourceWealth
    let widestBalance: String
    let widestTotal: String
    let wide: Bool

    var body: some View {
        Group {
            if wide { stacked } else {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 8) {
                        amount(stacked: false).fixedSize(horizontal: true, vertical: false)
                        Spacer(minLength: 0)
                        breakdown(indentation: 27).fixedSize(horizontal: true, vertical: false)
                    }
                    stacked
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .backgroundPreferenceValue(WealthAnchors.self) { anchors in
            GeometryReader { geo in
                if let a = anchors[.icon], let w = anchors[.worlds], let f = anchors[.flight] {
                    WealthFlow(resource: reading.resource, icon: geo[a], worlds: geo[w], flight: geo[f])
                }
            }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(reading.resource.capitalized)
        .accessibilityValue("Total \(spoken(reading.total)), worlds \(spoken(reading.worlds)), in flight \(spoken(reading.inFlight))")
    }

    private var stacked: some View {
        VStack(alignment: .leading, spacing: 8) {
            amount(stacked: true)
            breakdown(indentation: 54)
        }
    }

    private func amount(stacked: Bool) -> some View {
        HStack(spacing: 8) {
            if stacked { icon }
            VStack(alignment: .leading, spacing: 2) {
                Text(reading.resource.capitalized).font(.subheadline).foregroundStyle(OrbitPalette.muted)
                ZStack(alignment: .leading) {
                    Text(verbatim: widestTotal).hidden().accessibilityHidden(true)
                    Text(verbatim: ColonyResourceReading.whole(reading.total))
                }
                .font(.title3.weight(.semibold)).monospacedDigit()
            }
            if !stacked { icon }
        }
    }

    private var icon: some View {
        Image(reading.resource.capitalized)
            .resizable().scaledToFit().padding(4)
            .frame(width: 32, height: 32)
            .anchorPreference(key: WealthAnchors.self, value: .bounds) { [.icon: $0] }
            .accessibilityHidden(true)
    }

    private func breakdown(indentation: CGFloat) -> some View {
        ViewThatFits(in: .horizontal) {
            Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 0) {
                sourceRow("Worlds", value: reading.worlds, point: .worlds)
                sourceRow("In flight", value: reading.inFlight, point: .flight)
            }
            .fixedSize(horizontal: true, vertical: false)
            VStack(alignment: .leading, spacing: 8) {
                sourceBlock("Worlds", value: reading.worlds, point: .worlds)
                sourceBlock("In flight", value: reading.inFlight, point: .flight)
            }
        }
        .font(.subheadline)
        .padding(.leading, indentation)
    }

    private func sourceRow(_ title: String, value: Decimal?, point: WealthPoint) -> some View {
        GridRow {
            sourceTitle(title, point: point)
            ZStack(alignment: .trailing) {
                Text(verbatim: widestBalance).hidden().accessibilityHidden(true)
                Text(verbatim: ColonyResourceReading.whole(value))
            }
            .monospacedDigit()
            .gridColumnAlignment(.trailing)
        }
        .padding(.vertical, 2)
    }

    private func sourceBlock(_ title: String, value: Decimal?, point: WealthPoint) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            sourceTitle(title, point: point)
            Text(verbatim: ColonyResourceReading.whole(value))
                .monospacedDigit().lineLimit(1).minimumScaleFactor(0.6)
        }
    }

    private func sourceTitle(_ title: String, point: WealthPoint) -> some View {
        Text(title).foregroundStyle(OrbitPalette.muted)
            .anchorPreference(key: WealthAnchors.self, value: .bounds) { [point: $0] }
    }

    private func spoken(_ value: Decimal?) -> String {
        value == nil ? "unknown" : ColonyResourceReading.whole(value)
    }
}

private enum WealthPoint { case icon, worlds, flight }

private struct WealthAnchors: PreferenceKey {
    static let defaultValue: [WealthPoint: Anchor<CGRect>] = [:]
    static func reduce(value: inout [WealthPoint: Anchor<CGRect>], nextValue: () -> [WealthPoint: Anchor<CGRect>]) {
        value.merge(nextValue(), uniquingKeysWith: { _, next in next })
    }
}
