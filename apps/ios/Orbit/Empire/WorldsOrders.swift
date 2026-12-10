import SwiftUI

struct WorldOrders: View {
    @EnvironmentObject private var game: GameStore
    let colony: JSONValue
    let open: (DevelopmentArea, String?) -> Void
    @State private var reviewing = false
    private var building: JSONValue {
        game.overview["constructions"].arrayValue.first { $0["body"] == colony["id"] } ?? .null
    }
    private var batches: [JSONValue] {
        game.overview["progression"]["manufacturing"].arrayValue.filter { $0["body"] == colony["id"] }.sorted {
            ($0["first_start_at"].intValue ?? 0, $0["accepted_at"].intValue ?? 0, $0["id"].stringValue ?? "")
            < ($1["first_start_at"].intValue ?? 0, $1["accepted_at"].intValue ?? 0, $1["id"].stringValue ?? "")
        }
    }
    private var pendingType: String? {
        game.pendingCommand ? game.saved?.gameplayCommandType(on: colony["id"]) : nil
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            orderSection("Buildings", destinations: [.resources, .facilities]) {
                if let asset = building["building"].stringValue {
                    HStack {
                        Button {
                            open(DevelopmentArea.resourceOrder.contains(asset) ? .resources : .facilities, asset)
                        } label: {
                            VStack(alignment: .leading, spacing: 4) {
                                Text("\(DevelopFormat.label(asset)) · Level \(building["target_level"].intValue ?? 0)")
                                    .fontWeight(.medium)
                                WorldDeadline(due: building["due_at"].intValue)
                            }.frame(minHeight: 44)
                        }.buttonStyle(.plain)
                        Spacer()
                        Button("Cancel") { reviewing = true }
                            .frame(minWidth: 44, minHeight: 44).disabled(game.isSubmitting || game.pendingCommand)
                            .accessibilityLabel("Cancel construction of \(DevelopFormat.label(asset))")
                    }
                    ForEach(WaitingLevelOrder.entries(in: building)) { entry in
                        HStack {
                            WorldOrderLine(title: "\(entry.name) · \(entry.target)") {
                                Text("Queued").font(.caption).foregroundStyle(OrbitPalette.muted)
                            }
                            Spacer()
                            RemoveWaitingOrder(entry: entry)
                        }
                    }
                } else if pendingType == "StartUpgrade" || pendingType == "StartDemolition" {
                    Label("Checking construction order", systemImage: "clock")
                } else { Text("No construction in progress.").foregroundStyle(OrbitPalette.muted) }
            }
            orderSection("Shipyard & defense", destinations: [.shipyard, .defense]) {
                if batches.isEmpty && pendingType != "StartManufacture" {
                    Text("No ships or defenses in production.").foregroundStyle(OrbitPalette.muted)
                } else {
                    let queue = batches
                    ForEach(queue.indices, id: \.self) { index in
                        WorldBatch(batch: queue[index], queueDue: index == 0 && queue.count > 1 ? queue.last?["final_due_at"].intValue : nil)
                    }
                    if pendingType == "StartManufacture" {
                        Label("Checking manufacturing order", systemImage: "clock")
                    }
                }
            }
        }
        .font(.subheadline)
        .sheet(isPresented: $reviewing) {
            if let asset = building["building"].stringValue, let id = building["id"].stringValue {
                WorldCancelConstruction(id: id, asset: asset, paid: building["paid"], hasWaiting: !building["waiting"].arrayValue.isEmpty)
            }
        }
        .onChange(of: building["id"]) { _, _ in reviewing = false }
    }

    private func orderSection<Content: View>(_ title: String, destinations: [DevelopmentArea],
                                             @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 6) {
                    Text(title).fontWeight(.semibold).fixedSize(horizontal: true, vertical: false)
                    Spacer(minLength: 0)
                    links(destinations)
                }
                VStack(alignment: .leading, spacing: 0) {
                    Text(title).fontWeight(.semibold)
                    links(destinations)
                }
            }
            content()
        }
    }

    @ViewBuilder private func links(_ destinations: [DevelopmentArea]) -> some View {
        if destinations.contains(.shipyard) && !EmpireTraffic.enabled("Manufacturing", in: game.overview) {
            Text("Unavailable in this universe").font(.caption).foregroundStyle(OrbitPalette.muted)
        } else {
            HStack(spacing: 12) {
                ForEach(destinations) { area in
                    Button { open(area, nil) } label: {
                        Text(area.rawValue).fixedSize(horizontal: true, vertical: false).frame(minHeight: 44)
                    }.buttonStyle(.plain).foregroundStyle(OrbitPalette.ice)
                    .accessibilityLabel("\(area.rawValue) for \(ColonyLabel.name(colony))")
                }
            }
        }
    }
}

private struct WorldDeadline: View {
    @EnvironmentObject private var game: GameStore
    let due: Int?
    var label: String?
    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { _ in
            let remaining = (due ?? 0) - Int(game.serverNow.timeIntervalSince1970 * 1_000)
            Text(verbatim: remaining > 0 ? [label, DevelopFormat.duration(remaining)].compactMap { $0 }.joined(separator: " · ") : "Awaiting confirmation")
        }.font(.caption.monospacedDigit()).foregroundStyle(OrbitPalette.muted)
    }
}

private struct WorldBatch: View {
    let batch: JSONValue
    let queueDue: Int?
    var body: some View {
        let producing = batch["state"] == "Producing"
        let name = DevelopFormat.label(batch["item"]["id"].stringValue ?? "")
        WorldOrderLine(title: "\(name) · \(DevelopFormat.amount(batch["remaining"].stringValue, micro: false)) remaining") {
            WorldDeadline(due: batch[producing ? "next_due_at" : "first_start_at"].intValue, label: producing ? "Next unit" : "Starts in")
            WorldDeadline(due: batch["final_due_at"].intValue, label: "Order complete")
            if let queueDue { WorldDeadline(due: queueDue, label: "Entire queue") }
        }
    }
}

private struct WorldOrderLine<Detail: View>: View {
    let title: String
    @ViewBuilder let detail: Detail

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(title).fontWeight(.medium)
            detail
        }.padding(.vertical, 3)
    }
}

private struct WorldCancelConstruction: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    let id: String
    let asset: String
    let paid: JSONValue
    let hasWaiting: Bool
    @State private var failure: OrbitFailure?
    @State private var submitting = false

    var body: some View {
        NavigationStack {
            List {
                Section {
                    Text("Stop \(DevelopFormat.label(asset))? Progress will be lost.")
                    if hasWaiting { Text("All waiting orders will also be cleared.") }
                    ForEach(DevelopFormat.resources, id: \.self) { key in
                        LabeledContent(key.capitalized) {
                            ResourceAmount(resource: key, amount: DevelopFormat.amount(paid[key].stringValue, exact: true))
                        }
                    }
                } header: { Text("Full refund") }
                if let failure {
                    InboxProblem(failure: failure, retryTitle: "Check order") { Task { await game.refresh(); dismiss() } }
                }
                Section {
                    Button("Cancel construction", role: .destructive) {
                        guard !submitting, game.overview["constructions"].arrayValue.contains(where: { $0["id"].stringValue == id }) else { return }
                        submitting = true
                        Task {
                            defer { submitting = false }
                            do {
                                _ = try await game.submit(command: ["type": "CancelConstruction", "operation": .string(id)])
                                dismiss()
                            } catch { failure = .describe(error, operation: "Cancel construction of \(asset)") }
                        }
                    }.disabled(submitting || game.isSubmitting || game.pendingCommand)
                }
            }
            .navigationTitle("Cancel construction?").navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Keep building") { dismiss() } } }
        }.presentationDetents([.medium, .large])
    }
}
