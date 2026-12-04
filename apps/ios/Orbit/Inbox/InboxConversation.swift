import SwiftUI

@MainActor
final class InboxDrafts: ObservableObject {
    @Published var bodies: [String: String] = [:]

    func draft(_ key: String) -> Binding<String> {
        Binding(get: { self.bodies[key] ?? "" }, set: { self.bodies[key] = $0 })
    }

    func confirmed(_ action: JSONValue) {
        let key = action["type"] == "Send" ? action.mailText("player") : action["type"] == "Circular" ? action.mailText("alliance") : ""
        if !key.isEmpty, bodies[key] == action["body"].stringValue { bodies.removeValue(forKey: key) }
    }
}

@MainActor
private final class InboxThread: ObservableObject {
    @Published private(set) var messages: [JSONValue] = []
    @Published private(set) var contact: JSONValue = .null
    @Published private(set) var older: String?
    @Published private(set) var loadingOlder = false
    @Published private(set) var failure: OrbitFailure?
    private var generation = 0
    private var marked = ""
    private var marking = false

    func fetch(_ game: GameStore, peer: String, previous: Bool = false) async {
        guard let binding = game.player else { return }
        if previous && (older == nil || loadingOlder) { return }
        // Older and newer queries use opposite cursors. Merge them by permanent message ID.
        if previous { loadingOlder = true } else { generation += 1 }
        let request = generation, initial = contact == .null
        defer { if previous { loadingOlder = false } }
        do {
            var after = previous ? nil : messages.last?["id"].stringValue
            var seen = Set<String>()
            repeat {
                try Task.checkCancellation()
                let result = try await game.socialQuery([
                    "type": "Messages", "player": .string(peer), "limit": 50,
                    "before": previous ? older.map(JSONValue.string) ?? .null : .null,
                    "after": after.map(JSONValue.string) ?? .null
                ])
                try Task.checkCancellation()
                guard game.player == binding, previous || generation == request else { return }
                guard result["contact"]["player"] == .string(peer), case let .array(incoming) = result["messages"] else {
                    throw OrbitFailure.invalid("ios.inbox.thread.identity", "Messages did not return selected peer or message collection")
                }
                if !previous || initial { contact = result["contact"] }
                messages = InboxHistory.merge(messages, incoming)
                if previous || after == nil { older = result["next_cursor"].stringValue }
                if previous || after == nil || result["next_cursor"] == .null { break }
                guard let next = incoming.last?["id"].stringValue, next != after, seen.insert(next).inserted else {
                    throw OrbitFailure.invalid("ios.inbox.thread.cursor", "Forward history failed to advance")
                }
                after = next
            } while true
            failure = nil
            if !previous { await acknowledge(game, peer: peer) }
        } catch {
            guard !(error is CancellationError), !Task.isCancelled, previous || generation == request else { return }
            if let status = (error as? OrbitFailure)?.status, [401, 403, 404].contains(status) { contact = .null; messages = []; older = nil }
            failure = .describe(error, operation: previous ? "Load older messages" : "Open conversation")
        }
    }

    private func acknowledge(_ game: GameStore, peer: String) async {
        guard !marking, !game.pendingCommand, !game.isSubmitting, let message = messages.last,
              message.mailText("sender") != game.player?.player, let id = message["id"].stringValue, marked != id else { return }
        marking = true
        defer { marking = false }
        do {
            _ = try await game.socialCommand(["type": "Read", "player": .string(peer), "message": .string(id)])
            marked = id
            await game.refreshInboxBadge()
        } catch {
            if !(error is CancellationError) { failure = .describe(error, operation: "Mark opened conversation as read") }
        }
    }
}

enum InboxHistory {
    static func merge(_ current: [JSONValue], _ fresh: [JSONValue]) -> [JSONValue] {
        var byID: [String: JSONValue] = [:]
        for item in current + fresh { if let id = item["id"].stringValue { byID[id] = item } }
        return byID.values.sorted {
            let x = $0.mailText("sequence"), y = $1.mailText("sequence")
            return x.count == y.count ? x < y : x.count < y.count
        }
    }
}

struct InboxConversationScreen: View {
    let playerID: String
    @StateObject private var drafts: InboxDrafts
    @StateObject private var thread = InboxThread()
    @EnvironmentObject private var game: GameStore
    @Environment(\.scenePhase) private var phase
    @Environment(\.dismiss) private var dismiss
    @State private var replying: Bool
    @State private var expanded: [String: Bool] = [:]
    @State private var folded: Set<String>?
    @State private var reveal = false
    @State private var archive = false

    init(playerID: String, drafts: InboxDrafts? = nil, compose: Bool = false) {
        self.playerID = playerID
        _drafts = StateObject(wrappedValue: drafts ?? InboxDrafts())
        _replying = State(initialValue: compose)
    }

    private var writing: Bool {
        thread.contact != .null && thread.contact["blocked"] != true &&
            (replying || !(drafts.bodies[playerID] ?? "").isEmpty || thread.messages.isEmpty)
    }

    var body: some View {
        List {
            if let issue = thread.failure {
                InboxProblem(failure: issue) { Task { await thread.fetch(game, peer: playerID) } }
            }
            if thread.contact == .null && thread.failure == nil {
                ProgressView("Opening conversation")
            } else if thread.contact != .null {
                if thread.older != nil {
                    Button("Load older messages") { Task { await thread.fetch(game, peer: playerID, previous: true) } }.disabled(thread.loadingOlder)
                }
                if thread.messages.isEmpty {
                    Text("Start your conversation.").foregroundStyle(OrbitPalette.muted).listRowBackground(OrbitPalette.background)
                } else { letters }
                if thread.contact["blocked"] == true {
                    Text("Unblock this player to send a message.").foregroundStyle(OrbitPalette.muted).listRowBackground(OrbitPalette.background)
                } else if !writing {
                    Button("Reply", systemImage: "arrowshape.turn.up.left") { replying = true }
                        .listRowBackground(OrbitPalette.background)
                }
            }
        }
        .listStyle(.plain).scrollContentBackground(.hidden).background(OrbitPalette.background)
        .scrollDismissesKeyboard(.interactively)
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if writing {
                VStack(spacing: 0) {
                    Divider()
                    InboxComposer(target: playerID, name: thread.contact.mailText("username"), circular: false,
                                  focus: replying, drafts: drafts) {
                        replying = false
                        Task { await thread.fetch(game, peer: playerID) }
                    }.padding(.horizontal, 16).padding(.vertical, 6)
                }.background(OrbitPalette.background)
            }
        }
        .gamePageHeader().navigationTitle(thread.contact["username"].stringValue ?? "Conversation").navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if thread.contact != .null {
                ToolbarItem(placement: .topBarTrailing) {
                    InboxContactMenu(contact: thread.contact, hide: thread.messages.isEmpty ? nil : { archive = true }) {
                        Task { await thread.fetch(game, peer: playerID) }
                    }
                }
            }
        }
        .refreshable { await thread.fetch(game, peer: playerID) }
        .task(id: "\(playerID)-\(game.revision)-\(game.communityRevision)-\(phase == .active)") {
            guard phase == .active else { return }
            await thread.fetch(game, peer: playerID)
            while !Task.isCancelled {
                do { try await Task.sleep(for: .seconds(120)) } catch { return }
                await thread.fetch(game, peer: playerID)
            }
        }
        .onChange(of: thread.messages) { _, messages in
            if folded == nil && !messages.isEmpty {
                folded = Set(messages.count >= 5 ? messages.dropFirst().dropLast(2).map { $0.mailText("id") } : [])
            }
        }
        .confirmationDialog("Archive this conversation?", isPresented: $archive, titleVisibility: .visible) {
            if let id = thread.messages.last?["id"].stringValue {
                Button("Archive") {
                    Task {
                        do {
                            _ = try await game.socialCommand(["type": "Hide", "player": .string(playerID), "message": .string(id)])
                            await game.refreshInboxBadge()
                            dismiss()
                        } catch { game.report(error, operation: "Archive opened conversation") }
                    }
                }
            }
            Button("Cancel", role: .cancel) {}
        }
    }

    @ViewBuilder private var letters: some View {
        let fold = folded ?? [], last = thread.messages.last?.mailText("id")
        let firstFolded = thread.messages.first { fold.contains($0.mailText("id")) }?.mailText("id")
        ForEach(thread.messages, id: \.mailID) { message in
            let id = message.mailID
            if !reveal && id == firstFolded {
                Button("Show \(fold.count) earlier messages", systemImage: "chevron.up.chevron.down") { reveal = true }
                    .listRowBackground(OrbitPalette.background)
            }
            if reveal || !fold.contains(id) {
                let own = message["sender"] == game.binding["player"], open = expanded[id] ?? (id == last)
                VStack(alignment: .leading, spacing: 8) {
                    Button {
                        expanded[id] = !open
                    } label: {
                        VStack(alignment: .leading, spacing: 4) {
                            HStack(alignment: .firstTextBaseline) {
                                Text(own ? "You" : thread.contact.mailText("username")).font(.headline)
                                Spacer()
                                InboxMailDate(message["sent_at"])
                                Image(systemName: open ? "chevron.up" : "chevron.down").font(.caption2).foregroundStyle(OrbitPalette.muted)
                            }
                            Text(open ? "To \(own ? thread.contact.mailText("username") : "you")" : message.mailText("body"))
                                .font(.subheadline).lineLimit(1).foregroundStyle(OrbitPalette.muted)
                        }.frame(minHeight: 44).contentShape(Rectangle())
                    }.buttonStyle(.plain).accessibilityValue(open ? "Expanded" : "Collapsed")
                    if open { AllianceMarkdown(source: message.mailText("body")) }
                }.padding(.vertical, 4).listRowBackground(OrbitPalette.background)
            }
        }
    }
}

struct InboxMailDate: View {
    let timestamp: JSONValue
    init(_ timestamp: JSONValue) { self.timestamp = timestamp }
    var body: some View {
        let date = Date(timeIntervalSince1970: Double(timestamp.intValue ?? 0) / 1000)
        Text(date.formatted(date: .abbreviated, time: .shortened)).font(.caption).foregroundStyle(OrbitPalette.muted)
    }
}

extension JSONValue {
    var mailPlayerID: String { mailText("player") }
    var mailID: String { mailText("id") }
}
