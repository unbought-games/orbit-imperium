import SwiftUI

struct AllianceInvitation: Hashable {
    let alliance: String?
    let invite: String?

    init?(url: URL, universe: String, origin: URL = OrbitServer.origin) {
        guard url.scheme == origin.scheme, url.host == origin.host, url.port == origin.port, url.user == nil, url.password == nil else { return nil }
        let parts = url.pathComponents.filter { $0 != "/" }
        guard parts.count >= 2, parts[1].lowercased() == universe.lowercased() else { return nil }
        func id(_ text: String?) -> String? { text.flatMap(UUID.init(uuidString:))?.uuidString.lowercased() }
        switch (parts[0], parts.count) {
        case ("alliances", 3):
            guard let alliance = id(parts[2]) else { return nil }
            self.alliance = alliance; self.invite = nil
        case ("invite", 3):
            guard let token = id(parts[2]) else { return nil }
            self.alliance = nil; self.invite = token
        case ("join", 2):
            let query = URLComponents(url: url, resolvingAgainstBaseURL: true)?.queryItems ?? []
            let ids = query.filter { $0.name == "alliance" }, tokens = query.filter { $0.name == "invitation" }
            guard ids.count == 1, let alliance = id(ids.first?.value), tokens.count <= 1,
                  tokens.isEmpty || id(tokens.first?.value) != nil else { return nil }
            self.alliance = alliance; self.invite = id(tokens.first?.value)
        default: return nil
        }
    }
}

struct AllianceInvitationEntry: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @State private var link = ""
    @State private var destination: AllianceInvitation?
    var body: some View {
        Form {
            Section {
                TextField("Alliance link", text: $link, axis: .vertical).lineLimit(2...4)
                    .textInputAutocapitalization(.never).autocorrectionDisabled().keyboardType(.URL)
            } footer: { Text("Paste a public alliance page or an invitation from \(game.universeName).") }
            .listRowBackground(OrbitPalette.panel)
            OrbitPrimaryButton(title: "Open alliance", busy: false) {
                let string = link.trimmingCharacters(in: .whitespacesAndNewlines)
                if let url = URL(string: string), let player = game.player, let entry = AllianceInvitation(url: url, universe: player.universe) {
                    destination = entry
                } else {
                    game.report(OrbitFailure(site: "ios.alliance.invitation.url", message: "This link doesn’t open an alliance in this universe. Copy the full invitation and try again.",
                                             detail: "Open alliance link: origin, universe, route or identifiers did not match."), operation: "Open alliance invitation")
                }
            }.disabled(link.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty).listRowBackground(Color.clear).listRowInsets(.init())
        }.allianceList("Open alliance link").allianceKeyboard()
            .navigationDestination(item: $destination) { entry in
                AlliancePublicPage(model: model, allianceID: entry.alliance, invitation: entry.invite)
            }
    }
}
