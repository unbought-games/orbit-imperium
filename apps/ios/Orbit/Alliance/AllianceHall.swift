import SwiftUI

struct AllianceHallScreen: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @State private var title: JSONValue = .null
    private enum Destination: Hashable { case members, office, write, edit(String) }
    @State private var destination: Destination?
    private var summary: JSONValue { model.detail["summary"] }
    private var hall: JSONValue { model.detail["presentation"]["hall"] }
    private var address: String {
        if let expiry = title["expires_at"].intValue, TimeInterval(expiry) <= game.serverNow.timeIntervalSince1970 { return "Commander" }
        return title.allianceText("address", fallback: "Commander")
    }

    var body: some View {
        Group {
            if model.detail == .null { AllianceLanding(model: model) }
            else { hallList }
        }
        .navigationDestination(item: $destination) { route in
            if model.detail == .null { AllianceLanding(model: model) }
            else {
                switch route {
                case .members: AllianceRoster(model: model)
                case .office: AllianceOffice(model: model)
                case .write: AllianceNoticeEditor(model: model)
                case .edit(let id):
                    if let post = model.detail["posts"].arrayValue.first(where: { $0.allianceRowID == id }) {
                        AllianceNoticeEditor(model: model, post: post)
                    } else { ContentUnavailableView("Notice unavailable", systemImage: "text.bubble") }
                }
            }
        }
        .onChange(of: summary.allianceRowID) { _, _ in destination = nil }
    }

    private func row(_ title: String, icon: String, count: Int? = nil, to target: Destination) -> some View {
        Button { destination = target } label: {
            HStack {
                Label(title, systemImage: icon)
                Spacer()
                if let count { Text(count.formatted()).foregroundStyle(OrbitPalette.muted) }
                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(OrbitPalette.muted).accessibilityHidden(true)
            }.frame(maxWidth: .infinity, minHeight: 27, alignment: .leading).contentShape(Rectangle())
        }.buttonStyle(.plain)
    }

    private var hallList: some View {
        List {
            Section {
                AllianceHero(summary: summary, placement: hall["background"])
                    .listRowInsets(.init()).listRowBackground(Color.clear)
            }
            Section {
                VStack(alignment: .leading, spacing: 6) {
                    Text("Welcome home, \(address).").font(.system(.title3, design: .serif, weight: .semibold))
                    AllianceMarkdown(source: hall.allianceText("welcome_markdown", fallback: "Share a discovery, ask for a hand, or tell your allies what you’re building next."))
                        .foregroundStyle(OrbitPalette.muted)
                }.padding(.vertical, 3)
                if model.can("ViewMembers") {
                    row("Members", icon: "person.2", count: summary["member_count"].intValue, to: .members)
                }
                row("Alliance office", icon: "slider.horizontal.3", to: .office)
            }.listRowBackground(OrbitPalette.panel)
            if !model.detail["wars"].arrayValue.isEmpty {
                Section("Alliance wars") {
                    AllianceWarRows(model: model, wars: model.detail["wars"].arrayValue, alliance: summary["id"], manage: true)
                }.listRowBackground(OrbitPalette.panel)
            }
            Section {
                if !model.notice.isEmpty { Text(model.notice).font(.subheadline).foregroundStyle(OrbitPalette.muted) }
                if model.can("PublishPosts") {
                    row("Write a notice", icon: "square.and.pencil", to: .write)
                }
                if model.detail["posts"].arrayValue.isEmpty {
                    Text("No notices yet.").foregroundStyle(OrbitPalette.muted)
                }
                ForEach(model.detail["posts"].arrayValue, id: \.allianceRowID) { post in
                    AllianceNotice(model: model, post: post) { destination = .edit(post.allianceRowID) }
                }
                if model.detail["next_post_before"].stringValue != nil {
                    Button("Load older notices") { Task { await model.older(game: game) } }.disabled(model.busy)
                }
            } header: { Text("Noticeboard") }
            .listRowBackground(OrbitPalette.panel)
            if !hall.allianceText("community_markdown").isEmpty {
                Section("Our community") { AllianceMarkdown(source: hall.allianceText("community_markdown")) }.listRowBackground(OrbitPalette.panel)
            }
            Section {
                AllianceFacts(summary: summary).listRowInsets(.init())
                NavigationLink { AlliancePublicPage(model: model, allianceID: summary.allianceRowID) } label: {
                    Label("View public page", systemImage: "globe")
                }
                if let url = AlliancePublicPresentation.publicURL(summary) {
                    ShareLink(item: url) { Label("Share public page", systemImage: "square.and.arrow.up") }
                }
            }.listRowBackground(OrbitPalette.panel)
            AllianceHonors(allianceID: summary.allianceRowID).listRowBackground(Color.clear)
        }.allianceList("Alliance hall")
            .toolbar {
                NavigationLink { AllianceDirectory(model: model) } label: { Label("Discover alliances", systemImage: "magnifyingglass") }
            }
            .task(id: game.player?.player) {
                guard let player = game.player else { return }
                let value = try? await game.read("player-profiles", fields: ["source": ["type": "SelfAccount"]], headers: ["X-Orbit-Identity": "1"])
                if !Task.isCancelled { title = value?["players"].arrayValue.first(where: { $0.alliancePlayerID == player.player })?["title"] ?? .null }
            }
    }
}

private struct AllianceOffice: View {
    @ObservedObject var model: AllianceWorkspaceModel
    var body: some View {
        List {
            AllianceManagementLinks(model: model).listRowBackground(OrbitPalette.panel)
        }.allianceList("Alliance office")
    }
}

private struct AllianceRoster: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    private var members: [JSONValue] {
        model.detail["members"].arrayValue.sorted {
            if ($0["player"] == model.detail["leader"]) != ($1["player"] == model.detail["leader"]) { return $0["player"] == model.detail["leader"] }
            return $0.allianceText("username").localizedStandardCompare($1.allianceText("username")) == .orderedAscending
        }
    }
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                if model.can("ViewMembers") {
                    let roster = members
                    VStack(spacing: 0) {
                        ForEach(roster, id: \.alliancePlayerID) { member in
                            HStack(spacing: 12) {
                                NavigationLink {
                                    ReportPlayerProfile(playerID: member.alliancePlayerID, name: member.allianceText("username"), alliance: model.detail["summary"])
                                } label: {
                                    memberLabel(member)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .contentShape(Rectangle())
                                }.buttonStyle(.plain).accessibilityHint("Open empire dossier")
                                AllianceMemberActions(model: model, member: member)
                            }.padding(.vertical, 9)
                            if member.alliancePlayerID != roster.last?.alliancePlayerID { Divider() }
                        }
                    }.padding(.horizontal, 16).background(OrbitPalette.panel, in: RoundedRectangle(cornerRadius: 12))
                    if model.can("ViewActivity") {
                        Text("Recent means active in the last 15 minutes. Away means active within seven days. Inactive means seven days or longer.")
                            .font(.footnote).foregroundStyle(OrbitPalette.muted).padding(.horizontal, 4)
                    }
                } else { Text("You no longer have access to the roster.") }
            }.padding().frame(maxWidth: 680, alignment: .leading).frame(maxWidth: .infinity)
        }.background(OrbitPalette.background).navigationTitle("Members").navigationBarTitleDisplayMode(.inline)
    }
    private func memberLabel(_ member: JSONValue) -> some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 4) {
                let me = member.alliancePlayerID == game.player?.player
                Text(member.allianceText("username") + (me ? " · You" : "")).font(.headline)
                Text(AllianceRules.role(of: member, detail: model.detail)).font(.subheadline).foregroundStyle(OrbitPalette.gold)
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 8) { details(member) }
                    VStack(alignment: .leading, spacing: 4) { details(member) }
                }.font(.caption).foregroundStyle(OrbitPalette.muted)
            }
            Spacer(minLength: 0)
            Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(OrbitPalette.muted).accessibilityHidden(true)
        }
    }
    @ViewBuilder private func details(_ member: JSONValue) -> some View {
        if model.can("ViewActivity"), let activity = member["activity"].stringValue { Text(activity) }
        if let ms = member["joined_at"].intValue {
            Text("Joined \(Date(timeIntervalSince1970: Double(ms)/1000).formatted(date: .abbreviated, time: .omitted))")
        }
    }
}

private struct AllianceNotice: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let post: JSONValue
    @EnvironmentObject private var game: GameStore
    @State private var deleting = false
    let edit: () -> Void
    private var editable: Bool { post["author"].stringValue == game.player?.player || model.can("ManagePosts") }
    private var pinned: Bool { post["pinned"] == true }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .center) {
                VStack(alignment: .leading, spacing: 3) {
                    if pinned { Label("Pinned", systemImage: "pin.fill").font(.caption).foregroundStyle(OrbitPalette.gold) }
                    if !post.allianceText("title").isEmpty { Text(post.allianceText("title")).font(.headline) }
                    if post.allianceText("title").isEmpty { AllianceMarkdown(source: post.allianceText("body")) }
                }
                Spacer(minLength: 4)
                if editable || model.can("PinPosts") {
                    Menu {
                        if editable { Button("Edit notice", systemImage: "pencil", action: edit) }
                        if model.can("PinPosts") {
                            Button(pinned ? "Unpin notice" : "Pin notice", systemImage: pinned ? "pin.slash" : "pin") {
                                Task { _ = await model.run(["type": "PinPost", "alliance": model.detail["summary"]["id"],
                                                           "post": post["id"], "pinned": .bool(!pinned)], game: game) }
                            }
                        }
                        if editable { Button("Delete notice", systemImage: "trash", role: .destructive) { deleting = true } }
                    } label: { Image(systemName: "ellipsis").frame(width: 44, height: 44) }
                    .accessibilityLabel("Notice actions").disabled(model.busy)
                }
            }
            if !post.allianceText("title").isEmpty { AllianceMarkdown(source: post.allianceText("body")) }
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) { byline }
                VStack(alignment: .leading, spacing: 4) { byline }
            }.font(.caption).foregroundStyle(OrbitPalette.muted)
        }.padding(.vertical, 4)
            .alert("Delete notice?", isPresented: $deleting) {
                Button("Delete notice", role: .destructive) {
                    Task { _ = await model.run(["type": "DeletePost", "alliance": model.detail["summary"]["id"], "post": post["id"]], game: game) }
                }
                Button("Keep notice", role: .cancel) {}
            } message: { Text("This notice will be permanently removed.") }
    }

    @ViewBuilder private var byline: some View {
        NavigationLink {
            let stillMember = model.detail["members"].arrayValue.contains { $0["player"] == post["author"] }
            ReportPlayerProfile(playerID: post.allianceText("author"), name: post.allianceText("author_name"),
                                alliance: stillMember ? model.detail["summary"] : .null)
        } label: { Text(post.allianceText("author_name")) }
        .buttonStyle(.borderless).foregroundStyle(OrbitPalette.ice).accessibilityHint("Open empire dossier")
        if let ms = post["created_at"].intValue {
            Text(Date(timeIntervalSince1970: Double(ms) / 1000).formatted(date: .abbreviated, time: .shortened))
            if (post["updated_at"].intValue ?? ms) > ms { Text("Edited") }
        }
    }
}

private struct AllianceNoticeEditor: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let post: JSONValue
    @State private var title: String
    @State private var message: String
    @State private var revision: Int?
    @State private var attempted: JSONValue?
    @State private var discard = false
    private let draftKey: String
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss

    init(model: AllianceWorkspaceModel, post: JSONValue = .null) {
        self.model = model
        self.post = post
        let key = "notice-\(model.detail["summary"].allianceRowID)-\(post.allianceText("id", fallback: "new"))"
        draftKey = key
        _title = State(initialValue: model.drafts[key + "-title"] ?? post.allianceText("title"))
        _message = State(initialValue: model.drafts[key + "-body"] ?? post.allianceText("body"))
        _revision = State(initialValue: model.drafts[key + "-revision"].flatMap(Int.init) ?? model.detail["revision"].intValue)
    }
    var body: some View {
        Form {
            Section {
                TextField("Title (optional)", text: $title)
                TextField("Write a notice…", text: $message, axis: .vertical).lineLimit(5...14)
            } footer: { Text(title.count > 120 ? "Shorten the title to 120 characters." : message.count > 8000 ? "Shorten the message to 8,000 characters." : "Basic Markdown supported. Include a title or a message.") }
            .listRowBackground(OrbitPalette.panel)
            OrbitPrimaryButton(title: post == .null ? "Publish notice" : "Save notice", busy: model.sending) {
                Task {
                    var action: [String: JSONValue] = ["alliance": model.detail["summary"]["id"], "title": .string(title.trimmingCharacters(in: .whitespacesAndNewlines)), "body": .string(message)]
                    action["type"] = post == .null ? "CreatePost" : "EditPost"
                    if post != .null { action["post"] = post["id"] }
                    attempted = .object(action)
                    if await model.run(.object(action), game: game, expectedRevision: revision) { finish() }
                    else if !game.pendingCommand { attempted = nil }
                }
            }.disabled(game.pendingCommand || model.busy || title.count > 120 || message.count > 8000 || (title + message).trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                .listRowInsets(.init()).listRowBackground(Color.clear)
            if model.drafts[draftKey + "-body"] != nil || model.drafts[draftKey + "-title"] != nil {
                Button("Discard draft", role: .destructive) { discard = true }.listRowBackground(OrbitPalette.panel)
            }
            if revision != model.detail["revision"].intValue {
                Section("The board has changed") {
                    if post != .null, let latest = model.detail["posts"].arrayValue.first(where: { $0["id"] == post["id"] }) {
                        Text(latest.allianceText("title")).font(.headline)
                        AllianceMarkdown(source: latest.allianceText("body"))
                    }
                    Button("Use current board revision") { revision = model.detail["revision"].intValue }
                }.listRowBackground(OrbitPalette.panel)
            }
        }.allianceList(post == .null ? "Write a notice" : "Edit notice").allianceKeyboard()
            .alert("Discard your draft?", isPresented: $discard) {
                Button("Discard", role: .destructive, action: finish)
                Button("Keep editing", role: .cancel) {}
            }
            .onChange(of: title) { _, value in model.drafts[draftKey + "-title"] = value; rememberRevision() }
            .onChange(of: message) { _, value in model.drafts[draftKey + "-body"] = value; rememberRevision() }
            .onChange(of: revision) { _, _ in rememberRevision() }
            .onChange(of: game.communityRevision) { _, _ in
                if !model.sending, let attempted, game.lastCommunityAction == attempted,
                   attempted["body"].stringValue == message, attempted["title"].stringValue == title.trimmingCharacters(in: .whitespacesAndNewlines) { finish() }
            }
    }
    private func rememberRevision() {
        if let revision { model.drafts[draftKey + "-revision"] = String(revision) }
    }
    private func finish() {
        for suffix in ["-title", "-body", "-revision"] { model.drafts.removeValue(forKey: draftKey + suffix) }
        dismiss()
    }
}
