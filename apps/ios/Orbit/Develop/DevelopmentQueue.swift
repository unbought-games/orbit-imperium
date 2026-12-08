import SwiftUI

struct WaitingLevelOrder: Identifiable {
    let operation: String
    let revision: String?
    let index: Int
    let tailCount: Int
    let asset: String
    let level: Int
    let demolishing: Bool
    let host: String?

    var id: String { "\(operation):\(revision ?? ""):\(index)" }
    var name: String { DevelopFormat.label(asset) }
    var target: String { demolishing ? "Demolish to level \(level)" : "Level \(level)" }
    var removal: JSONValue? {
        guard let revision else { return nil }
        return ["type": "TrimDevelopmentQueue", "operation": .string(operation),
                "keep_waiting": .int(Int64(index)), "expected_revision": .string(revision)]
    }

    static func entries(in work: JSONValue) -> [Self] {
        guard let operation = work["id"].stringValue else { return [] }
        let entries = work["waiting"].arrayValue
        return entries.enumerated().compactMap { index, entry in
            guard let asset = entry["building"].stringValue ?? entry["research"].stringValue,
                  let level = entry["target_level"].intValue else { return nil }
            return Self(operation: operation, revision: work["queue_revision"].stringValue,
                        index: index, tailCount: entries.count - index, asset: asset, level: level,
                        demolishing: entry["action"] == "Demolition", host: entry["host"].stringValue)
        }
    }
}

private struct DevelopmentWork: Identifiable {
    let id: String
    let name: String
    let assetID: String
    let detail: String
    let due: Int?
    let start: Int?
    let cancellation: String?
    let waitingCount: Int
    let planned: WaitingLevelOrder?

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
        self.waitingCount = work["waiting"].arrayValue.count
        self.planned = nil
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

    init(planned: WaitingLevelOrder, hostName: String?) {
        self.id = planned.id
        self.assetID = planned.asset
        self.name = planned.name
        self.detail = [planned.target, hostName, "Queued"].compactMap { $0 }.joined(separator: " · ")
        self.planned = planned
        self.cancellation = nil
        self.due = nil
        self.start = nil
        self.waitingCount = 0
    }
}

struct DevelopmentQueue: View {
    @EnvironmentObject private var game: GameStore
    let scope: DevelopmentArea?
    var showIdle = false
    var itemID: String?

    private func levelOrders(_ operation: JSONValue, kind: String) -> [DevelopmentWork] {
        func hostName(_ id: String?) -> String? {
            guard let id else { return nil }
            return game.bodies.first { $0["id"].stringValue == id }.map(ColonyLabel.name) ?? "Former colony"
        }
        guard let active = DevelopmentWork(operation, kind: kind, hostName: hostName(operation["host"].stringValue)) else { return [] }
        let waiting = WaitingLevelOrder.entries(in: operation).map {
            DevelopmentWork(planned: $0, hostName: hostName($0.host))
        }
        if let itemID, itemID != active.assetID { return waiting.filter { $0.assetID == itemID } }
        return [active] + waiting
    }

    private var orders: [DevelopmentWork] {
        var all: [DevelopmentWork] = []
        let progress = game.overview["progression"]
        if scope == nil || scope == .resources || scope == .facilities {
            all += game.overview["constructions"].arrayValue
                .filter { $0["body"].stringValue == game.selectedBodyID }
                .flatMap { levelOrders($0, kind: "Building") }
        }
        if scope == nil || scope == .research {
            all += levelOrders(progress["research_operation"], kind: "Research")
        }
        if scope == nil || scope == .shipyard || scope == .defense {
            all += progress["manufacturing"].arrayValue.filter { $0["body"].stringValue == game.selectedBodyID }
                .compactMap { DevelopmentWork($0, kind: "Manufacture") }
                .filter { itemID == nil || itemID == $0.assetID }
        }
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
                                    if let entry = order.planned {
                                        RemoveWaitingOrder(entry: entry)
                                    } else if let type = order.cancellation {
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
                                if let due = order.due {
                                    TimelineView(.periodic(from: .now, by: 1)) { _ in
                                        let now = Int(game.serverNow.timeIntervalSince1970 * 1_000)
                                        let remaining = due - now
                                        let progress = order.start.flatMap { start in
                                            due > start ? Double(max(0, min(now - start, due - start))) / Double(due - start) : nil
                                        }
                                        WorkProgress(fraction: progress, caption: remaining > 0
                                            ? "\(DevelopFormat.duration(remaining)) remaining" : "Awaiting completion")
                                    }
                                } else if let entry = order.planned {
                                    let depth = game.overview["progression"]["limits"]["development_queue_depth"].intValue
                                    let slot = depth.map { "Slot \(entry.index + 2) of \($0)" }
                                    WorkProgress(fraction: 0, caption: [slot, "Paid at start"].compactMap { $0 }.joined(separator: " · "))
                                }
                            }.developPanel()
                        }
                    }
                }
            }
        }
    }
}

private struct WorkProgress: View {
    let fraction: Double?
    let caption: String

    var body: some View {
        VStack(spacing: 4) {
            if let fraction {
                ProgressView(value: fraction).tint(OrbitPalette.gold)
            }
            Text(caption).font(.caption).monospacedDigit().foregroundStyle(OrbitPalette.muted)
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
            Text(order.waitingCount == 0 ? "Progress will be lost. The resources spent on this order will be refunded." : "Progress will be lost and all waiting orders will be cleared. The active order’s resources will be refunded.")
        }
    }
}

struct RemoveWaitingOrder: View {
    @EnvironmentObject private var game: GameStore
    let entry: WaitingLevelOrder
    @State private var reviewing = false

    var body: some View {
        if let command = entry.removal {
            Button { reviewing = true } label: {
                Text("Remove").font(.subheadline)
                    .frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
            }
            .accessibilityLabel("Remove \(entry.name) level \(entry.level) from queue")
            .disabled(game.isSubmitting || game.pendingCommand)
            .confirmationDialog(entry.tailCount == 1 ? "Remove this order?" : "Remove \(entry.tailCount) orders?",
                                isPresented: $reviewing, titleVisibility: .visible) {
                Button(entry.tailCount == 1 ? "Remove order" : "Remove \(entry.tailCount) orders", role: .destructive) {
                    Task {
                        do { _ = try await game.submit(command: command) }
                        catch { game.report(error, operation: "Remove \(entry.name) from queue") }
                    }
                }
                Button("Keep orders", role: .cancel) {}
            } message: {
                Text(entry.tailCount == 1 ? "\(entry.name) level \(entry.level) will be removed from the queue." :
                        "\(entry.name) level \(entry.level) and every order after it will be removed. Earlier orders will continue.")
            }
        }
    }
}
