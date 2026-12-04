import SwiftUI

private struct DevelopmentWork: Identifiable {
    let id: String
    let name: String
    let assetID: String
    let detail: String
    let due: Int
    let start: Int?
    let cancellation: String?

    init?(_ work: JSONValue, kind: String, hostName: String? = nil) {
        let manufacture = kind == "Manufacture"
        guard let id = work["id"].stringValue,
              let asset = (manufacture ? work["item"]["id"] : work[kind == "Research" ? "research" : "building"]).stringValue,
              let due = work[manufacture ? "final_due_at" : "due_at"].intValue else { return nil }
        self.id = id
        self.assetID = asset
        self.name = DevelopFormat.label(asset)
        self.due = due
        self.start = work[manufacture ? "first_start_at" : "started_at"].intValue
        if manufacture {
            let remaining = DevelopFormat.amount(work["remaining"].stringValue, micro: false)
            let count = DevelopFormat.amount(work["quantity"].stringValue, micro: false)
            self.detail = "\(remaining) of \(count) remaining" + (work["state"] == "PaidQueued" ? " · Queued" : "")
            self.cancellation = nil
        } else {
            let level = work["target_level"].intValue.map { "Level \($0)" } ?? ""
            self.detail = [level, hostName].compactMap { $0 }.joined(separator: " · ")
            self.cancellation = kind == "Research" ? (work["can_cancel"] == true ? "CancelResearch" : nil) : "CancelConstruction"
        }
    }
}

struct DevelopmentQueue: View {
    @EnvironmentObject private var game: GameStore
    let scope: DevelopmentArea?
    var showIdle = false
    var itemID: String?
    private var orders: [DevelopmentWork] {
        var all: [DevelopmentWork] = []
        let progress = game.overview["progression"]
        if scope == nil || scope == .resources || scope == .facilities {
            all += game.overview["constructions"].arrayValue
                .filter { $0["body"].stringValue == game.selectedBodyID }
                .compactMap { DevelopmentWork($0, kind: "Building") }
        }
        if scope == nil || scope == .research {
            let research = progress["research_operation"]
            let host = game.bodies.first { $0["id"] == research["host"] }
            if let order = DevelopmentWork(research, kind: "Research", hostName: host.map(ColonyLabel.name)) {
                all.append(order)
            }
        }
        if scope == nil || scope == .shipyard || scope == .defense {
            all += progress["manufacturing"].arrayValue.filter { $0["body"].stringValue == game.selectedBodyID }
                .compactMap { DevelopmentWork($0, kind: "Manufacture") }
        }
        if let itemID { return all.filter { $0.assetID == itemID } }
        return all
    }
    var body: some View {
        let work = orders
        if !work.isEmpty || showIdle {
            DevelopSection(title: "Active orders") {
                if work.isEmpty {
                    Text("No active orders.").font(.subheadline).foregroundStyle(OrbitPalette.muted)
                } else {
                    VStack(spacing: 12) {
                        ForEach(work) { order in
                            VStack(alignment: .leading, spacing: 8) {
                                HStack {
                                    VStack(alignment: .leading, spacing: 3) {
                                        Text(order.name).font(.headline)
                                        Text(order.detail).font(.subheadline).foregroundStyle(OrbitPalette.muted)
                                    }
                                    Spacer()
                                    if let type = order.cancellation {
                                        WorkCancellation(order: order) {
                                            guard orders.contains(where: { $0.id == order.id }) else { return }
                                            Task {
                                                do { _ = try await game.submit(command: ["type": .string(type), "operation": .string(order.id)]) }
                                                catch { game.report(error, operation: "Cancel \(order.name)") }
                                            }
                                        }
                                        .disabled(game.pendingCommand || game.isSubmitting)
                                    }
                                }
                                TimelineView(.periodic(from: .now, by: 1)) { _ in
                                    let now = Int(game.serverNow.timeIntervalSince1970 * 1_000)
                                    let remaining = order.due - now
                                    if let start = order.start, order.due > start {
                                        ProgressView(value: Double(max(0, min(now - start, order.due - start))),
                                                     total: Double(order.due - start)).tint(OrbitPalette.gold)
                                    }
                                    Text(remaining > 0 ? "\(DevelopFormat.duration(remaining)) remaining" : "Awaiting completion")
                                        .font(.caption).monospacedDigit().foregroundStyle(OrbitPalette.muted)
                                }
                            }.developPanel()
                        }
                    }
                }
            }
        }
    }
}

private struct WorkCancellation: View {
    let order: DevelopmentWork
    let confirm: () -> Void
    @State private var reviewing = false

    var body: some View {
        Button { reviewing = true } label: {
            Text("Cancel").font(.subheadline)
                .frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
        }
        .accessibilityLabel("Cancel \(order.name)")
        .confirmationDialog("Cancel \(order.name)?", isPresented: $reviewing, titleVisibility: .visible) {
            Button("Cancel order", role: .destructive, action: confirm)
            Button("Keep order", role: .cancel) {}
        } message: {
            Text("Progress will be lost. The resources spent on this order will be refunded.")
        }
    }
}
