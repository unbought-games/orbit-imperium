import SwiftUI

struct EmpirePressTip: View {
    @EnvironmentObject private var game: GameStore
    let edition: EmpirePressEdition?
    @State private var copy = ""
    @State private var anonymous = false
    @State private var reportID: String?
    @State private var preview: JSONValue?
    @State private var previewKey = ""
    @State private var failed = false
    @State private var retry = 0
    @State private var attempted: JSONValue?
    @State private var delivered = false
    @State private var opened: EmpirePressEdition?

    private var key: String { "\(reportID ?? "")/\(anonymous)" }
    private var ready: Bool {
        !game.pendingCommand && !game.isSubmitting && !copy.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty &&
            copy.utf16.count <= 4000 && (reportID == nil || (preview != nil && previewKey == key))
    }

    var body: some View {
        Form {
            if delivered {
                Section {
                    Label("Tip delivered", systemImage: "checkmark.circle.fill").foregroundStyle(OrbitPalette.gold)
                    Text("The newsroom received your \(anonymous ? "anonymous" : "signed") submission.")
                    if let edition { Button("Read the paper") { opened = edition } }
                }.listRowBackground(OrbitPalette.panel)
            } else {
                Section {
                    TextField("What should the paper know?", text: $copy, axis: .vertical)
                        .lineLimit(4...10).accessibilityLabel("What should the paper know?")
                    Picker("Attribution", selection: $anonymous) {
                        Text("Me").tag(false)
                        Text("Anonymous").tag(true)
                    }
                } footer: {
                    VStack(alignment: .leading, spacing: 3) {
                        if !anonymous { Text("Source · Empire") }
                        if copy.utf16.count > 4000 { Text("Use 4,000 characters or fewer.") }
                    }
                }.listRowBackground(OrbitPalette.panel)
                Section {
                    if reportID != nil {
                        if let preview, previewKey == key {
                            NavigationLink {
                                PressReportPreview(attachment: preview)
                            } label: {
                                Label("Preview attached \(ReportObservation(payload: preview["payload"]).title.lowercased())", systemImage: "doc.text")
                            }
                        } else if failed {
                            Button("Retry report preview") { retry += 1 }
                        } else { ProgressView("Preparing report preview") }
                        Button("Remove attachment") { self.reportID = nil }
                    } else {
                        NavigationLink { PressReportPicker { reportID = $0 } } label: {
                            Label("Attach a report", systemImage: "paperclip")
                        }
                    }
                } footer: {
                    if reportID != nil {
                        Text(anonymous ? "Coordinates and identity are hidden in the newsroom copy." :
                                "The newsroom copy includes coordinates and can include ship appearances.")
                    }
                }.listRowBackground(OrbitPalette.panel)
                Section {
                    Button { Task { await send() } } label: {
                        Label(game.pendingCommand && game.saved?.community == .newspaper ? "Checking delivery…" : "Send tip", systemImage: "paperplane")
                    }.disabled(!ready)
                }.listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList().navigationTitle("Tip the paper").navigationBarTitleDisplayMode(.inline)
        .sheet(item: $opened) { EmpireEditionReader(url: $0.url).ignoresSafeArea() }
        .onAppear {
            // Reopen the submitted draft if the app was interrupted while waiting for a receipt.
            if attempted == nil, let previous = game.saved, previous.community == .newspaper {
                let action = previous.payload["action"]
                copy = action.allianceText("body"); anonymous = action["anonymous"] == true
                reportID = action["report"].stringValue; attempted = action
            }
        }
        .onChange(of: game.communityRevision) { _, _ in
            if let attempted, game.lastCommunityAction == attempted, action == attempted { delivered = true }
        }
        .task(id: "\(key)/\(retry)") { await loadPreview() }
    }

    private var action: JSONValue {
        ["type": "SubmitTip", "body": .string(copy), "anonymous": .bool(anonymous), "context": anonymous ? .null : "Empire",
         "report": reportID.map(JSONValue.string) ?? .null, "share_appearance": .bool(reportID != nil && !anonymous)]
    }

    private func send() async {
        guard ready else { return }
        let submitted = action
        attempted = submitted
        do { try await game.sendPressTip(submitted); if action == submitted { delivered = true } }
        catch { game.report(error, operation: "Deliver Empire tip to the newsroom") }
    }

    private func loadPreview() async {
        preview = nil; previewKey = ""; failed = false
        guard let reportID, let player = game.player else { return }
        let requestKey = key
        let payload: JSONValue = ["context": ["binding": player.json, "request_id": .string(UUID().uuidString.lowercased())],
                                  "query": ["type": "PreviewReport", "report": .string(reportID), "anonymous": .bool(anonymous)]]
        do {
            // Press query results contain the redacted attachment and no echoed request context.
            let result = try await game.request("\(player.base)/newspaper/query", method: "POST", body: payload)
            try Task.checkCancellation()
            guard game.player == player, key == requestKey else { return }
            guard result["attachment"]["payload"]["kind"].stringValue != nil else {
                throw OrbitFailure.invalid("ios.empire.press.preview", "PreviewReport response omitted its redacted observation")
            }
            preview = result["attachment"]; previewKey = requestKey
        } catch {
            if !Task.isCancelled, key == requestKey {
                failed = true; game.report(error, operation: "Preview report for newsroom tip")
            }
        }
    }
}

private struct PressReportPreview: View {
    let attachment: JSONValue
    var body: some View {
        let observation = ReportObservation(payload: attachment["payload"])
        let sections = observation.sections
        List {
            Text(ReportObservation.date(attachment["observed_at"])).listRowBackground(OrbitPalette.panel)
            ForEach(sections.indices, id: \.self) { index in
                Section(sections[index].title) {
                    ReportFactsView(facts: sections[index].facts, reportID: nil)
                }.listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList().navigationTitle(observation.title).navigationBarTitleDisplayMode(.inline)
    }
}

private struct PressReportPicker: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    let choose: (String) -> Void
    @State private var rows: [JSONValue] = []
    @State private var cursor: String?
    @State private var loading = false
    @State private var loaded = false
    @State private var failed = false
    var body: some View {
        List {
            ForEach(rows, id: \.pressReportID) { row in
                Button {
                    choose(row.pressReportID)
                    dismiss()
                } label: {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(ReportObservation(payload: row).title)
                        Text(ReportObservation.date(row["observed_at"])).font(.caption).foregroundStyle(.secondary)
                    }.frame(minHeight: 44)
                }.listRowBackground(OrbitPalette.panel)
            }
            if loaded && rows.isEmpty {
                Text("No attachable reports on this page.").foregroundStyle(.secondary).listRowBackground(OrbitPalette.panel)
            }
            if loading { ProgressView("Loading reports").listRowBackground(OrbitPalette.panel) }
            else if failed || cursor != nil {
                Button(failed ? "Retry reports" : "Load older reports") { Task { await load() } }.listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList().navigationTitle("Report to attach").navigationBarTitleDisplayMode(.inline)
        .task { if !loaded { await load() } }
    }
    private func load() async {
        guard !loading else { return }
        loading = true
        defer { loading = false }
        do {
            let list = try await game.read("reports", fields: ["cursor": cursor.map(JSONValue.string) ?? .null, "kind": .null,
                "filter": ["hidden": false, "unread_only": false, "starred_only": false, "sort": "newest"],
                "limit": 50, "include_hidden": false])
            try Task.checkCancellation()
            let page = list["data"]
            guard case .array(let items) = page["items"], let more = page["has_more"].boolValue,
                  !more || (page["next_cursor"].stringValue != nil && page["next_cursor"].stringValue != cursor) else {
                throw OrbitFailure.invalid("ios.press.report.page", "Report list lacked rows or a valid continuation")
            }
            let known = Set(rows.map(\.pressReportID))
            rows += items.filter { ["Combat", "ContactLost", "Espionage"].contains($0.allianceText("kind")) &&
                UUID(uuidString: $0.pressReportID) != nil && !known.contains($0.pressReportID) }
            cursor = more ? page["next_cursor"].stringValue : nil; failed = false; loaded = true
        } catch {
            if !Task.isCancelled { failed = true; game.report(error, operation: "List attachable newsroom reports") }
        }
    }
}

private extension JSONValue {
    var pressReportID: String { allianceText("id") }
}
