import SwiftUI

struct InboxRecipientScreen: View {
    @ObservedObject var drafts: InboxDrafts
    let sentCircular: () -> Void
    @EnvironmentObject private var game: GameStore
    @State private var players: [JSONValue]?
    @State private var alliance: JSONValue = .null
    @State private var query = ""
    @State private var limit = 50
    @State private var failure: OrbitFailure?
    @State private var sendingCircular = false

    var body: some View {
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        let rows = players?.filter { $0.mailPlayerID != game.player?.player && (term.isEmpty || $0.mailText("username").localizedCaseInsensitiveContains(term)) } ?? []
        List {
            if let failure { InboxProblem(failure: failure) { Task { await load() } } }
            if term.isEmpty, alliance["permissions"].arrayValue.contains("SendCircular") {
                Button { sendingCircular = true } label: {
                    Label("Circular to [\(alliance["summary"].mailText("tag"))]", systemImage: "megaphone")
                }.frame(minHeight: 44).listRowBackground(OrbitPalette.panel)
            }
            if players == nil && failure == nil { ProgressView("Loading players") }
            if players != nil && rows.isEmpty {
                ContentUnavailableView("No matching players", systemImage: "person.crop.circle.badge.questionmark")
            }
            ForEach(rows.prefix(limit), id: \.mailPlayerID) { row in
                NavigationLink {
                    InboxConversationScreen(playerID: row.mailPlayerID, drafts: drafts, compose: true)
                } label: {
                    Label(row.mailText("username"), systemImage: "person.crop.circle")
                        .frame(minHeight: 44)
                }.listRowBackground(OrbitPalette.background)
            }
            if rows.count > limit { Button("More players") { limit += 50 } }
        }
        .listStyle(.plain).scrollContentBackground(.hidden).background(OrbitPalette.background)
        .navigationTitle("New message").navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Search players by name")
        .onChange(of: query) { _, _ in limit = 50 }
        .task { await load() }.refreshable { await load() }
        .navigationDestination(isPresented: $sendingCircular) {
            List {
                Text("To all members of **\(alliance["summary"].mailText("name"))**").listRowBackground(OrbitPalette.background)
                InboxComposer(target: alliance["summary"].mailText("id"), name: alliance["summary"].mailText("name"), circular: true,
                              focus: true, drafts: drafts) {
                    sentCircular()
                }.listRowBackground(OrbitPalette.background)
            }
            .listStyle(.plain).scrollContentBackground(.hidden).background(OrbitPalette.background)
            .navigationTitle("Alliance circular").navigationBarTitleDisplayMode(.inline)
        }
    }

    private func load() async {
        do {
            async let directory = game.read("rankings", headers: ["X-Orbit-Alliance-Presentation": "1"])
            async let mine = game.allianceQuery(["type": "Mine"])
            let ranking = try await directory
            try Task.checkCancellation()
            guard case let .array(values) = ranking["players"] else { throw OrbitFailure.invalid("ios.inbox.recipients", "Rankings lacks players") }
            players = values
            alliance = try await mine["alliance"]
            failure = nil
        } catch {
            if !Task.isCancelled { failure = .describe(error, operation: "Load message recipients") }
        }
    }
}

struct InboxComposer: View {
    let target: String
    let name: String
    let circular: Bool
    let focus: Bool
    @ObservedObject var drafts: InboxDrafts
    let sent: () -> Void
    @EnvironmentObject private var game: GameStore
    @FocusState private var focused: Bool
    @State private var sending = false
    @State private var awaiting: JSONValue?

    private var text: String { drafts.bodies[target] ?? "" }
    private var length: Int { text.unicodeScalars.count }
    private var valid: Bool { !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && length <= 4000 && !target.isEmpty }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            TextField(circular ? "Write an alliance announcement…" : "Message \(name)…", text: drafts.draft(target), axis: .vertical)
                .lineLimit(3...8).focused($focused).accessibilityLabel(circular ? "Alliance announcement" : "Message")
                .padding(12).background(OrbitPalette.panel, in: RoundedRectangle(cornerRadius: 10))
            ViewThatFits(in: .horizontal) {
                HStack { count; Spacer(); sendButton }
                VStack(alignment: .leading) { count; sendButton }
            }
        }.padding(.vertical, 4).listRowBackground(OrbitPalette.background)
        .task { if focus { focused = true } }
        .onChange(of: game.communityRevision) { _, _ in
            // Exact receipt and exact draft must match. A later edit stays in the composer.
            if let awaiting, game.lastCommunityAction == awaiting {
                drafts.confirmed(awaiting)
                self.awaiting = nil
                focused = false
                sent()
            }
        }
    }

    private var count: some View {
        Text("Markdown · \(length.formatted()) / 4,000")
            .font(.caption).foregroundStyle(length > 4000 ? .red : OrbitPalette.muted)
    }

    private var sendButton: some View {
        Button {
            let action: JSONValue = circular ? ["type": "Circular", "alliance": .string(target), "body": .string(text)]
                : ["type": "Send", "player": .string(target), "body": .string(text)]
            sending = true
            awaiting = action
            Task {
                defer { sending = false }
                do {
                    _ = try await game.socialCommand(action)
                    if awaiting == action {
                        awaiting = nil
                        drafts.confirmed(action); focused = false; sent()
                    }
                } catch {
                    if !game.pendingCommand { awaiting = nil }
                    game.report(error, operation: circular ? "Send alliance circular" : "Send direct message")
                }
            }
        } label: {
            Label("Send", systemImage: "paperplane.fill").font(.subheadline.bold()).frame(minHeight: 32)
        }.buttonStyle(.borderedProminent).tint(OrbitPalette.gold).foregroundStyle(OrbitPalette.background)
        .accessibilityLabel(circular ? "Send circular" : "Send message")
        .keyboardShortcut(.return, modifiers: .command)
        .disabled(!valid || sending || game.isSubmitting || game.pendingCommand)
    }
}

struct InboxCircularReader: View {
    let item: InboxItem
    @ObservedObject var drafts: InboxDrafts
    @EnvironmentObject private var game: GameStore
    @Environment(\.scenePhase) private var scene
    @State private var acknowledged = false
    @State private var issue: OrbitFailure?

    var body: some View {
        List {
            if let issue { InboxProblem(failure: issue) { Task { await read() } } }
            VStack(alignment: .leading, spacing: 8) {
                Text(item.title).font(.system(.title2, design: .serif, weight: .semibold))
                Text(item.source["automated"] != true && item.source["sender"] == game.binding["player"] ? "You" : item.source.mailText("sender_name")).font(.headline)
                Text("To all members of [\(item.source.mailText("alliance_tag"))]").foregroundStyle(OrbitPalette.muted)
                InboxMailDate(item.source["sent_at"])
                Divider().padding(.vertical, 4)
                AllianceMarkdown(source: item.source.mailText("body"))
            }.padding(.vertical, 6).listRowBackground(OrbitPalette.background)
            if item.source["automated"] != true && item.source["sender"] != game.binding["player"] {
                NavigationLink {
                    InboxConversationScreen(playerID: item.source.mailText("sender"), drafts: drafts, compose: true)
                } label: { Label("Reply privately", systemImage: "arrowshape.turn.up.left") }.listRowBackground(OrbitPalette.background)
            }
        }
        .listStyle(.plain).scrollContentBackground(.hidden).background(OrbitPalette.background)
        .navigationTitle("Alliance circular").navigationBarTitleDisplayMode(.inline)
        .task(id: scene) { if scene == .active { await read() } }
    }

    private func read() async {
        guard item.unread, !acknowledged else { return }
        do {
            _ = try await game.socialCommand(["type": "ReadCircular", "circular": .string(item.sourceID)])
            acknowledged = true; issue = nil
            await game.refreshInboxBadge()
        } catch {
            if !Task.isCancelled { issue = .describe(error, operation: "Mark opened circular as read") }
        }
    }
}
