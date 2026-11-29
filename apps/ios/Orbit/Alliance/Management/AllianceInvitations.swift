import SwiftUI

struct AdminInvitations: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @State private var copied = false
    private var summary: JSONValue { model.detail["summary"] }
    var body: some View {
        AdminForm {
            if !model.can("ManageRecruitment") { AdminAccessLost() }
            else {
                if let invitation = model.detail["invitation"].stringValue {
                    let url = OrbitServer.origin.appending(path: "invite/\(summary.allianceText("universe"))/\(invitation)")
                    Section {
                        Text(url.absoluteString).textSelection(.enabled).font(.footnote)
                        Button(copied ? "Copied" : "Copy invitation link") { UIPasteboard.general.url = url; copied = true }
                        ShareLink("Share invitation", item: url)
                        NavigationLink("Preview invitation") { AllianceScreen(allianceID: summary.allianceText("id"), invitation: invitation) }
                        NavigationLink("Recruitment image") { AdminRecruitmentCard(path: url.path + "/image", name: summary.allianceText("tag")) }
                    } header: { Text("Invitation link") } footer: { Text("This link has no expiry. Your joining rules still apply.") }
                    Section("Link controls") {
                        AdminConfirm(title: "Replace link", message: "Previously shared links will stop working. A new invitation will be created.") { change(true) }
                        AdminConfirm(title: "Disable link", message: "This invitation will stop working. Players can still visit your public recruitment page.") { change(false) }
                    }.disabled(model.busy)
                } else {
                    Section {
                        Button("Create invitation link") { change(true) }.disabled(model.busy)
                    } footer: { Text("Share a link to your alliance. Your joining rules still apply.") }
                }
                AdminRewardInvitations(model: model)
            }
        }.allianceList("Invitations")
    }
    private func change(_ enabled: Bool) {
        Task { if await model.adminCommand("SetInvitation", ["enabled": .bool(enabled)], game: game) { copied = false } }
    }
}

struct AdminRecruitmentCard: View {
    let path: String
    let name: String
    @EnvironmentObject private var game: GameStore
    @State private var file: URL?
    @State private var image: UIImage?
    @State private var failed = false
    var body: some View {
        VStack(spacing: 16) {
            if let image, let file {
                Image(uiImage: image).resizable().scaledToFit().accessibilityLabel("Recruitment card for \(name)")
                ShareLink("Share recruitment image", item: file)
            } else if failed {
                Button("Reload recruitment image") { Task { await load() } }
            } else { ProgressView("Loading recruitment image") }
        }.padding().frame(maxWidth: .infinity, maxHeight: .infinity).allianceList("Recruitment image").task { await load() }
            .onDisappear { if let file { try? FileManager.default.removeItem(at: file) } }
    }
    private func load() async {
        failed = false
        do {
            let bytes = try await game.requestBytes(path)
            try Task.checkCancellation()
            guard let decoded = UIImage(data: bytes) else { throw OrbitFailure.invalid("ios.alliance.card.image", "Recruitment card response was not an image") }
            let url = FileManager.default.temporaryDirectory.appending(path: "\(name)-\(UUID().uuidString.prefix(8))-recruitment.png")
            try bytes.write(to: url, options: .atomic)
            file = url; image = decoded
        } catch is CancellationError {} catch { failed = true; game.report(error, operation: "Download alliance recruitment card") }
    }
}

private struct AdminRewardInvitations: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @State private var owner: JSONValue = .null
    @State private var requestIDs: [String: String] = [:]
    @State private var busy = false
    @State private var copied = ""
    @State private var failed = false
    var body: some View {
        Group {
            if failed { Button("Reload referral invitations") { Task { await load() } } }
            if owner["program"]["start_at"].stringValue != nil && owner["program"]["status"] != "inactive" {
                ForEach(["combined", "alliance_public"], id: \.self) { kind in
                    Section {
                        if kind == "alliance_public" && model.detail["invitation"] == .null {
                            Text("Create an invitation link to share alliance-only credit.").foregroundStyle(.secondary)
                        } else {
                            let existing = owner["invitations"].arrayValue.filter { matches($0, kind: kind) }
                            if existing.isEmpty {
                                Button("Create and copy link") { Task { await create(kind) } }
                                    .disabled(busy || owner["capabilities"]["invite"] != true)
                            } else {
                                ForEach(existing.compactMap { $0["code"].stringValue }, id: \.self) { code in
                                    if let item = existing.first(where: { $0.allianceText("code") == code }), let url = shareURL(item) {
                                        ShareLink("Share invitation", item: url)
                                        Button(copied == code ? "Copied" : "Copy link") { copy(url, code: code) }
                                    } else { Text("This invitation is unavailable on this server.").foregroundStyle(.secondary) }
                                }
                            }
                        }
                    } header: { Text(kind == "combined" ? "You and your alliance" : "Alliance referral") } footer: {
                        Text(kind == "combined" ? "Credit goes to you and your alliance." : "Credit goes to the alliance only.")
                    }
                }
            }
        }.task(id: model.detail["summary"].allianceText("id")) { await load() }
    }
    private func matches(_ item: JSONValue, kind: String) -> Bool {
        guard let player = game.player else { return false }
        let alliance = item["alliance"]
        return item["kind"] == .string(kind) && item["game_id"] == "orbit-imperium" &&
            item["destination"]["universe_id"] == .string(player.universe) && alliance["universe_id"] == .string(player.universe) &&
            alliance["epoch_id"] == .string(player.epoch) && alliance["alliance_id"] == model.detail["summary"]["id"]
    }
    private func shareURL(_ item: JSONValue) -> URL? {
        let code = item.allianceText("code")
        guard code.range(of: #"^[A-Za-z0-9][A-Za-z0-9_.:-]{0,199}$"#, options: .regularExpression) != nil,
              let source = URLComponents(string: item.allianceText("url")),
              let origin = URLComponents(url: OrbitServer.origin, resolvingAgainstBaseURL: false),
              source.scheme == origin.scheme, source.host == origin.host, source.port == origin.port,
              source.user == nil, source.password == nil, source.query == nil, source.fragment == nil,
              source.path == "/invite/\(code)" else { return nil }
        var url = origin
        let summary = model.detail["summary"]
        url.path = model.detail["invitation"].stringValue.map { "/invite/\(summary.allianceText("universe"))/\($0)" }
            ?? "/alliances/\(summary.allianceText("universe"))/\(summary.allianceText("id"))"
        url.queryItems = [.init(name: "rewards_invitation", value: code)]
        return url.url
    }
    private func load() async {
        do { owner = try await game.request("/v1/rewards"); failed = false }
        catch is CancellationError {} catch { failed = true; game.report(error, operation: "Load alliance referral invitations") }
    }
    private func create(_ kind: String) async {
        guard let player = game.player, !busy else { return }
        busy = true; defer { busy = false }
        let id = requestIDs[kind] ?? UUID().uuidString.lowercased()
        requestIDs[kind] = id
        do {
            let result = try await game.request("/v1/rewards/actions", method: "POST", body: [
                "contract_version": 1, "request_id": .string(id), "action": ["type": "create_invitation", "kind": .string(kind),
                "game_id": "orbit-imperium", "universe_id": .string(player.universe), "alliance": [
                    "universe_id": .string(player.universe), "epoch_id": .string(player.epoch), "alliance_id": model.detail["summary"]["id"]]]])
            owner = result["owner"]
            guard let item = owner["invitations"].arrayValue.first(where: { $0["code"] == result["result"]["code"] && matches($0, kind: kind) }),
                  let url = shareURL(item) else { throw OrbitFailure.invalid("ios.alliance.invitation.destination", "Created invitation lacked a matching same-origin destination") }
            requestIDs[kind] = nil
            copy(url, code: item.allianceText("code"))
        } catch is CancellationError {} catch { game.report(error, operation: "Create alliance referral invitation") }
    }
    private func copy(_ url: URL, code: String) { UIPasteboard.general.url = url; copied = code }
}
