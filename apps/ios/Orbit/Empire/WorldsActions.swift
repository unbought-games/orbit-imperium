import SwiftUI

enum WorldName {
    static func trimmed(_ name: String) -> String {
        name.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    static func problem(_ name: String, kind: String) -> String? {
        if name.unicodeScalars.contains(where: { $0.properties.generalCategory == .control }) {
            return "Names cannot contain control characters."
        }
        if !(1...40).contains(trimmed(name).unicodeScalars.count) {
            return "Use 1–40 characters for the \(kind.lowercased()) name."
        }
        return nil
    }
}

struct WorldRenameSheet: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    @FocusState private var editing: Bool
    @State private var draft: String
    @State private var failure: OrbitFailure?
    @State private var submitting = false
    let colony: JSONValue
    private var kind: String { colony["kind"].stringValue ?? "Planet" }
    private var problem: String? { WorldName.problem(draft, kind: kind) }
    private var canSave: Bool {
        problem == nil && WorldName.trimmed(draft) != colony["name"].stringValue && !submitting && !game.isSubmitting && !game.pendingCommand
    }

    init(colony: JSONValue) {
        self.colony = colony
        _draft = State(initialValue: colony["name"].stringValue ?? "")
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("\(kind) name", text: $draft)
                        .focused($editing).submitLabel(.done)
                        .onSubmit(save)
                } header: { Text(ColonyLabel.coordinates(colony)) }
                  footer: {
                    if let problem { Text(problem) }
                    else { Text("Public name · 1–40 characters · Free to change anytime") }
                }
                if let failure {
                    InboxProblem(failure: failure, retryTitle: "Check name") {
                        Task { await game.refresh(); self.failure = nil }
                    }
                }
            }
            .navigationTitle("Rename \(kind.lowercased())").navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(submitting ? "Saving…" : "Save", action: save).disabled(!canSave)
                }
            }.onAppear { editing = true }
        }.presentationDetents([.medium, .large])
    }

    private func save() {
        guard canSave else { return }
        submitting = true
        editing = false
        let name = WorldName.trimmed(draft)
        Task {
            defer { submitting = false }
            do {
                _ = try await game.submit(command: ["type": "World", "action": [
                    "type": "RenamePlanet", "body": colony["id"], "name": .string(name)
                ]])
                dismiss()
            } catch { failure = .describe(error, operation: "Rename \(kind.lowercased()) \(ColonyLabel.coordinates(colony))") }
        }
    }
}

struct WorldAbandonmentQuote {
    let blockers: [String]
    let losses: [JSONValue]
    let release: Date
    private let planetID: JSONValue
    private let hash: String

    init(_ value: JSONValue, planetID: JSONValue) throws {
        guard planetID.stringValue != nil, value["body"] == planetID,
              let terms = value["terms_hash"].stringValue, !terms.isEmpty,
              let releaseAt = value["release_at"].intValue,
              case let .array(rawBlockers) = value["blockers"], rawBlockers.allSatisfy({ $0.stringValue != nil }),
              case let .array(losses) = value["losses"],
              losses.contains(where: { $0["id"] == planetID && $0["kind"] == "Planet" }),
              losses.allSatisfy(Self.completeLoss) else {
            throw OrbitFailure.invalid("ios.empire.abandon.quote", "Abandonment review did not match the requested planet or lacked complete terms, blockers, or losses.")
        }
        self.planetID = planetID
        self.hash = terms
        self.blockers = rawBlockers.compactMap(\.stringValue)
        self.losses = losses
        self.release = Date(timeIntervalSince1970: Double(releaseAt) / 1_000)
    }

    private static func completeLoss(_ loss: JSONValue) -> Bool {
        guard loss["id"].stringValue != nil, FleetAddress(loss["coordinates"]) != nil,
              ["Moon", "Planet"].contains(loss["kind"].stringValue ?? ""),
              completeResources(loss["resources"]),
              case let .object(buildings) = loss["buildings"], buildings.values.allSatisfy({ $0.intValue != nil }),
              case let .array(inventory) = loss["inventory"],
              inventory.allSatisfy({ $0["item"]["id"].stringValue != nil && ColonyResourceReading.number($0["count"]) != nil }),
              case let .array(build) = loss["construction"], case let .array(manufacture) = loss["manufacturing"] else { return false }
        return (build + manufacture).allSatisfy {
            $0["item"].stringValue != nil && ColonyResourceReading.number($0["quantity"]) != nil && completeResources($0["paid"])
        }
    }

    private static func completeResources(_ value: JSONValue) -> Bool {
        DevelopFormat.resources.allSatisfy { ColonyResourceReading.number(value[$0]) != nil }
    }

    var command: JSONValue? {
        guard blockers.isEmpty else { return nil }
        return ["type": "World", "action": ["type": "AbandonPlanet", "body": planetID, "expected_terms_hash": .string(hash)]]
    }
}

struct WorldAbandonmentSheet: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    let colony: JSONValue
    @State private var quote: WorldAbandonmentQuote?
    @State private var failure: OrbitFailure?
    @State private var checking = false
    @State private var submitting = false

    var body: some View {
        NavigationStack {
            List {
                Section {
                    Text("Abandoning \(ColonyLabel.name(colony)) [\(ColonyLabel.coordinates(colony))] permanently deletes the planet and its moon. Resources, buildings, ships, defenses and unfinished work are lost without refund. Completed research survives.")
                }
                if checking { ProgressView("Checking this planet…") }
                if let failure {
                    InboxProblem(failure: failure, retryTitle: "Review losses") { Task { await review() } }
                }
                if let quote {
                    if !quote.blockers.isEmpty {
                        Section("Before you can abandon this planet") {
                            ForEach(quote.blockers, id: \.self) { Text($0) }
                            Button("Check again") { Task { await review() } }.disabled(checking)
                        }
                    }
                    ForEach(quote.losses, id: \.lossID) { loss in WorldLosses(loss: loss) }
                    Section {
                        Text(verbatim: quote.release.formatted(date: .long, time: .standard))
                        Text(verbatim: quote.release.formatted(.iso8601)).font(.footnote).foregroundStyle(OrbitPalette.muted)
                    } header: { Text("Position available again") }
                      footer: { Text("Production continues until abandonment. Incoming enemy fleets do not prevent abandonment.") }
                    Section {
                        Button(submitting ? "Abandoning planet…" : "Yes, abandon planet", role: .destructive) { abandon() }
                            .disabled(quote.command == nil || checking || submitting || game.isSubmitting || game.pendingCommand)
                    } footer: { Text("This cannot be undone.") }
                }
            }.fleetList()
            .navigationTitle("Abandon planet?").navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Keep planet") { dismiss() } } }
            .task { await review() }
        }
    }

    private func review() async {
        guard !checking, !submitting else { return }
        checking = true
        failure = nil
        quote = nil
        defer { checking = false }
        do {
            let response = try await game.query("world", fields: ["type": "AbandonmentQuote", "body": colony["id"]])
            try Task.checkCancellation()
            quote = try WorldAbandonmentQuote(response["data"], planetID: colony["id"])
        } catch {
            if !Task.isCancelled { failure = .describe(error, operation: "Review abandonment losses at \(ColonyLabel.coordinates(colony))") }
        }
    }

    private func abandon() {
        guard !submitting, !checking, !game.pendingCommand, !game.isSubmitting, let command = quote?.command else { return }
        submitting = true
        Task {
            defer { submitting = false }
            do { _ = try await game.submit(command: command); dismiss() }
            catch {
                quote = nil
                failure = .describe(error, operation: "Abandon planet at \(ColonyLabel.coordinates(colony))")
            }
        }
    }
}

private struct WorldLosses: View {
    let loss: JSONValue
    var body: some View {
        let buildings = loss["buildings"].objectValue.filter { ($0.value.intValue ?? 0) > 0 }.sorted { $0.key < $1.key }
        let inventory = loss["inventory"].arrayValue
        let unfinished = loss["construction"].arrayValue + loss["manufacturing"].arrayValue
        Section {
            resources(loss["resources"])
            DisclosureGroup("Buildings and stationed units") {
                ForEach(buildings, id: \.key) { name, value in
                    LabeledContent(DevelopFormat.label(name), value: "Level \(value.intValue ?? 0)")
                }
                ForEach(inventory.indices, id: \.self) { index in
                    let item = inventory[index]
                    LabeledContent(DevelopFormat.label(item["item"]["id"].stringValue ?? ""),
                                   value: DevelopFormat.amount(item["count"].stringValue, micro: false))
                }
                if buildings.isEmpty && inventory.isEmpty { Text("None") }
            }
            if !unfinished.isEmpty {
                VStack(alignment: .leading, spacing: 10) {
                    Text("Unfinished work lost without refund").font(.headline)
                    ForEach(unfinished.indices, id: \.self) { index in
                        let work = unfinished[index]
                        Text("\(DevelopFormat.amount(work["quantity"].stringValue, micro: false)) × \(DevelopFormat.label(work["item"].stringValue ?? ""))")
                        resources(work["paid"])
                    }
                }
            }
        } header: {
            Text("\(ColonyLabel.name(loss)) [\(ColonyLabel.coordinates(loss))] · \(loss["kind"].stringValue ?? "")")
        }
    }

    private func resources(_ amounts: JSONValue) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(DevelopFormat.resources, id: \.self) { resource in
                ResourceAmount(resource: resource, amount: DevelopFormat.amount(amounts[resource].stringValue, exact: true))
            }
        }
    }
}

private extension JSONValue {
    var lossID: String { self["id"].stringValue ?? "" }
}
