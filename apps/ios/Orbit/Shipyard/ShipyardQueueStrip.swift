import SwiftUI

struct ShipyardQueueStrip: View {
    @EnvironmentObject private var game: GameStore
    @State private var expanded = false

    var body: some View {
        let batches = ShipyardBatch.orders(from: game.overview, body: game.selectedBodyID)
        let pending = game.pendingCommand && game.saved?.gameplayCommandType(on: game.selectedBody["id"]) == "StartManufacture"
        VStack(alignment: .leading, spacing: 0) {
            if let first = batches.first {
                TimelineView(.periodic(from: .now, by: 1)) { _ in
                    let now = Int(game.serverNow.timeIntervalSince1970 * 1_000)
                    VStack(alignment: .leading, spacing: 0) {
                        Button { expanded.toggle() } label: {
                            VStack(alignment: .leading, spacing: 8) {
                                ViewThatFits(in: .horizontal) {
                                    HStack {
                                        batchLabel(first)
                                        Spacer(minLength: 8)
                                        time(first, now: now)
                                        chevron
                                    }
                                    VStack(alignment: .leading, spacing: 4) {
                                        HStack { batchLabel(first); Spacer(); chevron }
                                        time(first, now: now)
                                    }
                                }
                                if let fraction = first.unitProgress(now: now) {
                                    GeometryReader { geometry in
                                        ZStack(alignment: .leading) {
                                            Rectangle().fill(OrbitPalette.ice.opacity(0.14))
                                            Rectangle().fill(OrbitPalette.ice)
                                                .frame(width: geometry.size.width * fraction)
                                        }
                                    }
                                    .frame(height: 3)
                                    .accessibilityHidden(true)
                                }
                            }.padding(11).frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                            .contentShape(Rectangle())
                        }.buttonStyle(.plain)
                        .accessibilityHint(expanded ? "Hide production queue details" : "Show production queue details")
                        .accessibilityIdentifier("shipyard-production-queue")

                        if expanded {
                            VStack(alignment: .leading, spacing: 7) {
                                queueLine("Order complete", end: first.finalDue, now: now)
                                ForEach(batches.dropFirst()) { batch in
                                    Divider().overlay(OrbitPalette.muted.opacity(0.2))
                                    batchLabel(batch)
                                    queueLine("Starts in", end: batch.start, now: now)
                                    queueLine("Order complete", end: batch.finalDue, now: now)
                                }
                                if batches.count > 1 {
                                    queueLine("Entire queue", end: batches.last?.finalDue, now: now)
                                }
                            }.padding(.horizontal, 11).padding(.bottom, 10)
                        }
                    }
                }
            } else if !pending {
                Label("Production queue idle", systemImage: "square.stack.3d.up")
                    .font(.subheadline).foregroundStyle(OrbitPalette.muted)
                    .padding(.horizontal, 11).padding(.vertical, 9)
            }
            if pending {
                Label("Checking manufacturing order", systemImage: "clock")
                    .font(.subheadline).foregroundStyle(OrbitPalette.gold).padding(11)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(ShipyardPlate(cut: 6).fill(OrbitPalette.panel.opacity(0.68)))
        .overlay { ShipyardPlate(cut: 6).stroke(OrbitPalette.ice.opacity(0.21), lineWidth: 0.75) }
        .onChange(of: game.selectedBodyID) { _, _ in expanded = false }
    }

    private var chevron: some View {
        Image(systemName: expanded ? "chevron.up" : "chevron.down")
            .font(.caption2.weight(.semibold)).foregroundStyle(OrbitPalette.ice).accessibilityHidden(true)
    }

    private func batchLabel(_ batch: ShipyardBatch) -> some View {
        Text("\(batch.name) × \(batch.remaining)").font(.subheadline.weight(.semibold))
            .foregroundStyle(.white)
            .accessibilityLabel("\(batch.name), \(batch.remaining) remaining")
    }

    private func time(_ batch: ShipyardBatch, now: Int) -> some View {
        queueLine(batch.producing ? "Next unit" : "Starts in", end: batch.producing ? batch.nextDue : batch.start, now: now)
    }

    private func queueLine(_ label: String, end: Int?, now: Int) -> some View {
        let interval = (end ?? now) - now
        let value = interval > 0 ? DevelopFormat.duration(interval) : "Awaiting confirmation"
        return Text(verbatim: "\(label) · \(value)")
            .font(.caption.monospacedDigit()).foregroundStyle(OrbitPalette.muted)
    }
}

struct ShipyardBatch: Identifiable {
    let id: String
    let name: String
    let remaining: String
    let start: Int?
    let accepted: Int
    let finalDue: Int?
    let nextDue: Int?
    let unitDuration: Double
    let producing: Bool

    init?(_ entry: JSONValue) {
        guard let id = entry["id"].stringValue, let hull = entry["item"]["id"].stringValue else { return nil }
        self.id = id
        name = DevelopFormat.label(hull)
        remaining = DevelopFormat.amount(entry["remaining"].stringValue, micro: false)
        start = entry["first_start_at"].intValue
        accepted = entry["accepted_at"].intValue ?? 0
        finalDue = entry["final_due_at"].intValue
        nextDue = entry["next_due_at"].intValue
        unitDuration = Double(entry["unit_duration_ms"].intValue ?? 0)
        producing = entry["state"] == "Producing"
    }

    func unitProgress(now: Int) -> CGFloat? {
        guard producing, let nextDue, unitDuration > 0 else { return nil }
        return max(0, min(1, 1 - (Double(nextDue) - Double(now)) / unitDuration))
    }

    static func orders(from view: JSONValue, body: String) -> [Self] {
        view["progression"]["manufacturing"].arrayValue
            .filter { $0["body"].stringValue == body }
            .compactMap(Self.init)
            .sorted { ($0.start ?? 0, $0.accepted, $0.id) < ($1.start ?? 0, $1.accepted, $1.id) }
    }
}
