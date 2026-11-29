import SwiftUI

struct ReportSharingView: View {
    @EnvironmentObject private var game: GameStore
    let reportID: String
    let onHeader: (JSONValue, UInt64) -> Void

    @State private var names = false
    @State private var coordinates = false
    @State private var status: JSONValue?
    @State private var busy = false
    @State private var copied = false
    @State private var failed = false

    private var url: URL? {
        guard let token = status?["token"].stringValue, UUID(uuidString: token) != nil else { return nil }
        return OrbitServer.origin.appending(path: "reports/shared/\(token)")
    }
    var body: some View {
        List {
            Section {
                Text("Anyone with the link can read and forward this report. It includes the report time and observed results. Fleet IDs and return times stay private.")
                    .font(.subheadline)
            }.listRowBackground(OrbitPalette.panel)
            if failed {
                Button("Retry sharing status") { perform("Status") }.disabled(busy).listRowBackground(OrbitPalette.panel)
            } else if status == nil {
                ProgressView("Checking sharing").listRowBackground(OrbitPalette.panel)
            } else if let url {
                Section {
                    LabeledContent("Names", value: status?["options"]["include_identity"] == true ? "Included" : "Hidden")
                    LabeledContent("Coordinates", value: status?["options"]["include_coordinates"] == true ? "Included" : "Hidden")
                    Text(url.absoluteString).font(.footnote).foregroundStyle(OrbitPalette.muted).textSelection(.enabled)
                    Button { UIPasteboard.general.url = url; copied = true } label: {
                        Label(copied ? "Link copied" : "Copy link", systemImage: copied ? "checkmark" : "doc.on.doc")
                    }
                    ShareLink(item: url) { Label("Send link", systemImage: "square.and.arrow.up") }
                    Link(destination: url) { Label("Preview shared report", systemImage: "safari") }
                } header: { Text("Active link") } footer: {
                    Text("To change these settings, stop sharing and create a new link.")
                }.listRowBackground(OrbitPalette.panel)
                Section {
                    Button("Stop sharing", role: .destructive) { perform("Revoke") }
                } footer: { Text("Revoking the link stops future access. People may have saved a copy.") }
                .listRowBackground(OrbitPalette.panel)
            } else {
                Section {
                    Toggle("Include player and planet names", isOn: $names)
                    Toggle("Include target and origin coordinates", isOn: $coordinates)
                } header: { Text("Visible to readers") } footer: {
                    Text("Readers may recognize a battle from its numbers. Revealed names are recorded at publication.")
                }.listRowBackground(OrbitPalette.panel)
                Section {
                    OrbitPrimaryButton(title: busy ? "Creating link…" : "Create share link", busy: busy) { perform("Create") }
                } footer: {
                    Text("Creating a link stars this report. Archiving from the reader revokes its link.")
                }.listRowBackground(OrbitPalette.panel)
            }
        }
        .disabled(busy).fleetList().navigationTitle("Share report").navigationBarTitleDisplayMode(.inline)
        .task(id: reportID) { await act("Status") }
    }
    private func perform(_ type: String) { Task { await act(type) } }
    private func act(_ type: String) async {
        guard !busy, let player = game.player else { return }
        busy = true
        defer { busy = false }
        do {
            let action: JSONValue = type == "Create" ?
                ["type":"Create","options":["include_identity":.bool(names),"include_coordinates":.bool(coordinates)]] : ["type":.string(type)]
            let context: JSONValue = ["binding":player.json, "request_id":.string(UUID().uuidString.lowercased())]
            let response = try await game.request("\(player.base)/reports/\(reportID)/share", method: "POST", body: ["context":context,"action":action])
            guard game.player == player else { return }
            guard response["header"]["id"].stringValue == reportID,
                  let rev = response["viewer_revision"].stringValue.flatMap(UInt64.init),
                  response["token"] == .null || response["token"].stringValue.flatMap(UUID.init(uuidString:)) != nil else {
                throw OrbitFailure.invalid("ios.report.sharing.response", "Sharing \(type) returned unexpected report, token or revision")
            }
            status = response
            onHeader(response["header"], rev)
            copied = false
            failed = false
            if type == "Revoke" { names = false; coordinates = false }
        } catch {
            if !Task.isCancelled && game.player == player {
                failed = true
                game.report(error, operation: "\(type) sharing for report \(reportID)")
            }
        }
    }
}
