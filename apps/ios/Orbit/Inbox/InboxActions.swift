import SwiftUI

struct InboxContactAction: Identifiable {
    let title: String
    let symbol: String
    let action: JSONValue
    var id: String { title }
    var destructive: Bool { ["RemoveFriend", "Block"].contains(action.mailText("type")) }

    static func options(_ contact: JSONValue, viewer: String) -> [Self] {
        let player = contact["player"], request = contact["request"], blocked = contact["blocked"] == true
        guard player != .null else { return [] }
        var result: [Self] = []
        if !blocked && request == .null {
            result.append(.init(title: "Add friend", symbol: "person.badge.plus", action: ["type": "RequestFriend", "player": player]))
        } else if request != .null {
            let accepted = contact["accepted"] == true, outgoing = contact.mailText("requested_by") == viewer
            if !accepted && !outgoing {
                result.append(.init(title: "Accept friend", symbol: "person.badge.plus", action: ["type": "AcceptFriend", "player": player, "request": request]))
            }
            result.append(.init(title: accepted ? "Remove friend" : outgoing ? "Cancel request" : "Decline request",
                                symbol: "person.badge.minus", action: ["type": "RemoveFriend", "player": player, "request": request]))
        }
        result.append(.init(title: blocked ? "Unblock player" : "Block player", symbol: "hand.raised",
                            action: ["type": blocked ? "Unblock" : "Block", "player": player]))
        return result
    }
}

struct InboxContactMenu: View {
    let contact: JSONValue
    var hide: (() -> Void)?
    let changed: () -> Void
    @EnvironmentObject private var game: GameStore
    @State private var confirm: InboxContactAction?
    @State private var busy = false

    var body: some View {
        Menu {
            ForEach(InboxContactAction.options(contact, viewer: game.player?.player ?? "")) { option in
                Button(role: option.destructive ? .destructive : nil) {
                    if option.destructive { confirm = option } else { run(option) }
                } label: { Label(option.title, systemImage: option.symbol) }
            }
            if let hide { Button("Archive conversation", systemImage: "archivebox", action: hide) }
        } label: { Label("Contact options for \(contact.mailText("username"))", systemImage: "ellipsis.circle").labelStyle(.iconOnly).frame(width: 44, height: 44) }
        .disabled(busy || game.isSubmitting || game.pendingCommand)
        .confirmationDialog(confirm.map { "\($0.title) · \(contact.mailText("username"))?" } ?? "",
                            isPresented: Binding(get: { confirm != nil }, set: { if !$0 { confirm = nil } }),
                            titleVisibility: .visible, presenting: confirm) { option in
            Button(option.title, role: .destructive) { run(option) }
            Button("Cancel", role: .cancel) {}
        } message: { option in
            if option.action["type"] == "Block" { Text("Blocking ends any friendship or pending request and prevents messages between you.") }
        }
    }

    private func run(_ option: InboxContactAction) {
        busy = true
        Task {
            defer { busy = false }
            do {
                _ = try await game.socialCommand(option.action)
                changed()
                await game.refreshInboxBadge()
            } catch { game.report(error, operation: option.title) }
        }
    }
}

struct InboxContactRow: View {
    let contact: JSONValue
    @ObservedObject var drafts: InboxDrafts
    let changed: () -> Void
    @EnvironmentObject private var game: GameStore

    var body: some View {
        HStack {
            NavigationLink {
                InboxConversationScreen(playerID: contact.mailPlayerID, drafts: drafts)
            } label: {
                HStack {
                    Image(systemName: "person.crop.circle").foregroundStyle(OrbitPalette.ice)
                    VStack(alignment: .leading, spacing: 4) {
                        Text(contact.mailText("username")).font(.headline)
                        if contact["request"] != .null && contact["accepted"] == false {
                            Text(contact["requested_by"] == game.binding["player"] ? "Friend request sent" : "Wants to be your friend")
                                .font(.caption).foregroundStyle(OrbitPalette.muted)
                        }
                    }
                }.frame(maxWidth: .infinity, alignment: .leading)
            }
            InboxContactMenu(contact: contact, changed: changed)
        }.buttonStyle(.borderless).listRowBackground(OrbitPalette.background)
    }
}

struct InboxArchiveScreen: View {
    let apply: ([InboxItem]) -> Void
    @EnvironmentObject private var game: GameStore
    @AppStorage("orbit.inbox.archive.age") private var age = "24"
    @AppStorage("orbit.inbox.archive.customHours") private var custom = ""
    @State private var candidates: [InboxItem]?
    @State private var failure: OrbitFailure?
    @State private var confirmation: [InboxItem]?

    var body: some View {
        let hours = Double(age == "custom" ? custom : age)
        let old = (candidates ?? []).filter { item in
            guard let hours, hours.isFinite, hours > 0 else { return false }
            return item.date < game.serverNow.addingTimeInterval(-hours * 3600)
        }
        Form {
            Section {
                Picker("Older than", selection: $age) {
                    Text("24 hours").tag("24"); Text("7 days").tag("168"); Text("30 days").tag("720"); Text("Custom").tag("custom")
                }
                if age == "custom" { TextField("Hours", text: $custom).keyboardType(.decimalPad).accessibilityLabel("Hours") }
                Button("Archive older (\(old.count))") { confirmation = old }.disabled(candidates == nil || old.isEmpty)
            } footer: {
                Text("Applies to the entire inbox. Starred reports and pending applications stay in your inbox.")
            }.listRowBackground(OrbitPalette.panel)
            Section {
                if let candidates {
                    Button("Archive all (\(candidates.count))") { confirmation = candidates }.disabled(candidates.isEmpty)
                } else if failure == nil { ProgressView("Loading inbox") }
            }.listRowBackground(OrbitPalette.panel)
            if let failure { InboxProblem(failure: failure) { Task { await load() } } }
        }
        .scrollContentBackground(.hidden).background(OrbitPalette.background)
        .gamePageHeader().navigationTitle("Archive inbox items").navigationBarTitleDisplayMode(.inline)
        .task { await load() }
        .confirmationDialog("Archive \(confirmation?.count ?? 0) inbox items?", isPresented: Binding(
            get: { confirmation != nil }, set: { if !$0 { confirmation = nil } }), titleVisibility: .visible, presenting: confirmation) { items in
                Button("Archive") { apply(items) }; Button("Cancel", role: .cancel) {}
        } message: { _ in Text("You can move these items back from Archived.") }
    }

    private func load() async {
        do {
            let items = try await InboxMailbox.eligibleForArchive(game)
            try Task.checkCancellation()
            candidates = items; failure = nil
        } catch {
            if !Task.isCancelled { failure = .describe(error, operation: "Load entire inbox for archive") }
        }
    }
}

struct InboxProblem: View {
    let failure: OrbitFailure
    var retryTitle = "Retry"
    let retry: () -> Void
    @State private var showingDetails = false

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(failure.message).font(.subheadline)
            HStack(spacing: 20) {
                Button(action: retry) { Text(retryTitle).frame(minWidth: 44, minHeight: 44) }
                Button { showingDetails = true } label: { Text("Details").frame(minWidth: 44, minHeight: 44) }
            }.font(.subheadline).buttonStyle(.borderless)
        }
        .listRowBackground(OrbitPalette.panel)
        .sheet(isPresented: $showingDetails) { OrbitFailureDetails(issue: failure) }
    }
}
