import SwiftUI

extension AllianceWorkspaceModel {
    func adminDraft(_ key: String) -> JSONValue? {
        guard let text = drafts["admin/" + key] else { return nil }
        return try? JSONDecoder().decode(JSONValue.self, from: Data(text.utf8))
    }
    func rememberAdminDraft(_ value: JSONValue?, key: String) {
        drafts["admin/" + key] = value.flatMap { try? JSONEncoder().encode($0) }.flatMap { String(data: $0, encoding: .utf8) }
    }
    func adminCommand(_ type: String, _ fields: [String: JSONValue] = [:], game: GameStore, revision: Int? = nil) async -> Bool {
        guard let id = detail["summary"]["id"].stringValue else { return false }
        let action = fields.merging(["type": .string(type), "alliance": .string(id)]) { _, new in new }
        return await run(.object(action), game: game, expectedRevision: revision)
    }
}

struct AdminForm<Rows: View>: View {
    @ViewBuilder let rows: () -> Rows
    var body: some View { Form { rows().listRowBackground(OrbitPalette.panel) } }
}

struct AdminRows<Content: View>: View {
    let items: [JSONValue]
    var key = "id"
    @ViewBuilder var content: (JSONValue) -> Content
    var body: some View {
        ForEach(items.compactMap { item in item[key].stringValue.map { (id: $0, value: item) } }, id: \.id) { row in
            content(row.value)
        }
    }
}

struct AdminConfirm: View {
    let title: String
    let message: String
    var destructive = true
    let action: () -> Void
    @State private var reviewing = false
    var body: some View {
        Button(title, role: destructive ? .destructive : nil) { reviewing = true }
            .alert(title + "?", isPresented: $reviewing) {
                Button("Cancel", role: .cancel) {}
                Button(title, role: destructive ? .destructive : nil, action: action)
            } message: { Text(message) }
    }
}

struct AllianceManagementLinks: View {
    @ObservedObject var model: AllianceWorkspaceModel
    var body: some View {
        if model.can("ViewApplications") {
            NavigationLink { AdminApplications(model: model) } label: {
                HStack {
                    Label("Applications", systemImage: "person.badge.clock")
                    Spacer()
                    if !model.detail["applications"].arrayValue.isEmpty {
                        Text("\(model.detail["applications"].arrayValue.count)").foregroundStyle(.secondary)
                    }
                }
            }
        }
        if model.can("ManageRoles") || model.can("AssignRoles") {
            NavigationLink { AdminRoles(model: model) } label: { Label("Roles", systemImage: "person.badge.key") }
        }
        NavigationLink { AdminSettings(model: model) } label: { Label("Settings", systemImage: "gearshape") }
        if model.can("ViewAudit") {
            NavigationLink { AdminAudit(model: model) } label: { Label("Audit", systemImage: "clock.arrow.circlepath") }
        }
    }
}

struct AdminAccessLost: View {
    var body: some View {
        ContentUnavailableView("Access changed", systemImage: "lock", description: Text("Return to your alliance to see the actions available to you."))
    }
}

private struct AdminApplications: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    var body: some View {
        AdminForm {
            if !model.can("ViewApplications") { AdminAccessLost() }
            else {
                let applications = model.detail["applications"].arrayValue
                if applications.isEmpty {
                    ContentUnavailableView("No pending applications", systemImage: "person.2", description: Text("Share your public recruitment page to reach prospective members."))
                } else {
                    if model.detail["summary"]["recruitment"] == "Closed" { Text("Recruitment is closed. Pending applications can still be reviewed.").foregroundStyle(.secondary) }
                    AdminRows(items: applications) { applicant in
                        NavigationLink {
                            AllianceApplicationDestination(model: model, applicationID: applicant.allianceText("id"))
                        } label: {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(applicant.allianceText("username")).font(.headline)
                                if !applicant.allianceText("text").isEmpty { Text(applicant.allianceText("text")).lineLimit(2).foregroundStyle(.secondary) }
                            }
                        }
                    }
                }
                if let id = model.detail["summary"]["id"].stringValue {
                    NavigationLink("Recruitment page") { AllianceScreen(allianceID: id) }
                }
            }
        }.allianceList("Applications").refreshable { await model.refresh(game: game) }
    }
}

struct AllianceApplicationDestination: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let applicationID: String
    @EnvironmentObject private var game: GameStore
    @State private var outcome = ""
    @State private var receiptFailed = false
    @State private var reading = false
    var body: some View {
        AdminForm {
            if !model.can("ViewApplications") { AdminAccessLost() }
            else if let app = model.detail["applications"].arrayValue.first(where: { $0.allianceText("id") == applicationID }) {
                Section {
                    NavigationLink { InboxConversationScreen(playerID: app.allianceText("player")) } label: { Text(app.allianceText("username")).font(.headline) }
                    if !app.allianceText("text").isEmpty { AllianceMarkdown(source: app.allianceText("text")) }
                }
                if model.can("ProcessApplications") {
                    Section {
                        Button("Accept application") { decide("Accept", applicant: app) }
                        AdminConfirm(title: "Reject application", message: "Reject \(app.allianceText("username"))’s application?") { decide("Reject", applicant: app) }
                    }.disabled(model.busy || reading || game.pendingCommand || game.isSubmitting)
                }
                if receiptFailed { Button("Retry marking as read") { Task { await acknowledge() } } }
            } else { Text(outcome.isEmpty ? "This application is no longer pending." : outcome) }
        }.allianceList("Alliance application")
            .task(id: model.can("ProcessApplications") && model.detail["applications"].arrayValue.contains(where: { $0.allianceText("id") == applicationID }) ? applicationID : "") {
                if model.detail["applications"].arrayValue.contains(where: { $0.allianceText("id") == applicationID }) { await acknowledge() }
            }
    }
    private func acknowledge() async {
        guard model.can("ProcessApplications"), !reading else { return }
        reading = true
        defer { reading = false }
        do {
            let view = try await game.socialQuery(["type": "Circulars", "cursor": .null, "limit": 1, "include_application_notices": true])
            try Task.checkCancellation()
            if view["application_notices"].arrayValue.contains(where: { $0.allianceText("id") == applicationID && $0["read"] == false }) {
                _ = try await game.socialCommand(["type": "ReadApplication", "application": .string(applicationID)])
                await game.refreshInboxBadge()
            }
            receiptFailed = false
        } catch is CancellationError {} catch {
            receiptFailed = true
            game.report(error, operation: "Mark opened alliance application as read")
        }
    }
    private func decide(_ decision: String, applicant: JSONValue) {
        Task {
            if await model.adminCommand(decision, ["application": applicant["id"]], game: game) {
                outcome = "\(applicant.allianceText("username"))’s application was \(decision == "Accept" ? "accepted" : "rejected")."
            }
        }
    }
}

private struct AdminAudit: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @State private var playerProfile: String?
    private let labels = [
        "Create": "Created the alliance", "Join": "Joined the alliance", "Apply": "Applied to join",
        "Withdraw": "Withdrew an application", "Accept": "Accepted application", "Reject": "Rejected application",
        "Leave": "Left the alliance", "Kick": "Removed member", "Update": "Updated alliance settings",
        "SavePresentation": "Updated alliance presentation", "SetRecruitmentProfile": "Updated recruitment preferences",
        "SetInvitation": "Changed invitation link", "CreateInvitation": "Created invitation link",
        "ReplaceInvitation": "Replaced invitation link", "DisableInvitation": "Disabled invitation link",
        "CreateRole": "Created role", "UpdateRole": "Updated role", "DeleteRole": "Deleted role",
        "AssignRoles": "Changed roles", "Transfer": "Transferred leadership", "Disband": "Disbanded the alliance",
        "CreatePost": "Published notice", "EditPost": "Edited notice", "DeletePost": "Deleted notice",
        "PinPost": "Changed notice pin", "PinNotice": "Pinned notice", "UnpinPost": "Unpinned notice",
        "EmpireRemoved": "Empire removed", "Succession": "Leadership passed to"
    ]
    var body: some View {
        AdminForm {
            if !model.can("ViewAudit") { AdminAccessLost() }
            else if model.detail["audit"].arrayValue.isEmpty { ContentUnavailableView("No activity yet", systemImage: "clock") }
            else {
                AdminRows(items: model.detail["audit"].arrayValue) { entry in
                    VStack(alignment: .leading, spacing: 4) {
                        let action = entry.allianceText("action")
                        Text(labels[action] ?? (action == "SaveRole" ? (entry["target"] == .null ? "Created role" : "Updated role") : action)).font(.headline)
                        if let subject = subject(entry) {
                            if let player = subject["player"].stringValue, player != game.player?.player {
                                Button(subject.allianceText("label")) { playerProfile = player }
                                    .buttonStyle(.borderless).accessibilityHint("Open conversation")
                            } else { Text(subject.allianceText("label")) }
                        }
                        ViewThatFits(in: .horizontal) {
                            HStack(spacing: 6) { byline(entry) }
                            VStack(alignment: .leading, spacing: 3) { byline(entry) }
                        }.font(.footnote)

                    }.padding(.vertical, 2)
                }
            }
        }.allianceList("Audit").refreshable { await model.refresh(game: game) }
            .navigationDestination(item: $playerProfile) { InboxConversationScreen(playerID: $0) }
    }
    @ViewBuilder private func byline(_ entry: JSONValue) -> some View {
        if let actor = entry["actor"].stringValue, actor != game.player?.player {
            Button(entry.allianceText("actor_name")) { playerProfile = actor }
                .buttonStyle(.borderless).accessibilityHint("Open conversation")
        } else { Text(entry.allianceText("actor_name")).foregroundStyle(.secondary) }
        if let millis = entry["at"].intValue {
            Text(Date(timeIntervalSince1970: Double(millis)/1000).formatted(date: .abbreviated, time: .shortened))
                .foregroundStyle(.secondary)
        }
    }
    private func subject(_ entry: JSONValue) -> JSONValue? {
        if entry["subject"]["label"].stringValue != nil { return entry["subject"] }
        let id = entry["target"] == .null ? entry["id"] : entry["target"]
        let member = model.detail["members"].arrayValue.first { $0["player"] == id }
        switch entry.allianceText("action") {
        case "AssignRoles", "Kick", "Transfer":
            return ["label": member?["username"] ?? "Unknown player", "player": id]
        case "Accept", "Reject", "Withdraw":
            let applicant = model.detail["applications"].arrayValue.first { $0["id"] == id }
            let player = applicant?["player"] ?? model.detail["audit"].arrayValue.first { $0["id"] == id && $0["action"] == "Apply" }?["actor"]
            let name = model.detail["members"].arrayValue.first { $0["player"] == player }?["username"]
            return ["label": applicant?["username"] ?? name ?? "Former applicant", "player": player ?? .null]
        case "SaveRole", "CreateRole", "UpdateRole", "DeleteRole":
            let role = model.detail["roles"].arrayValue.first { $0["id"] == id }
            return ["label": role?["name"] ?? (entry["action"] == "DeleteRole" ? "Deleted role" : "Unavailable role")]
        case "CreatePost", "EditPost", "DeletePost", "PinPost", "PinNotice", "UnpinPost":
            let post = model.detail["posts"].arrayValue.first { $0["id"] == id }
            return ["label": post?["title"] ?? "Unavailable notice"]
        default: return nil
        }
    }
}


/// Preserve only edited fields while navigating inside the current Alliance workspace.
struct AdminDraftForm: ViewModifier {
    @ObservedObject var model: AllianceWorkspaceModel
    let key: String
    let values: JSONValue
    let defaults: JSONValue
    @Binding var revision: Int?
    let restore: (JSONValue) -> Void

    func body(content: Content) -> some View {
        content.onAppear {
            guard revision == nil else { return }
            let cached = model.adminDraft(key)
            var fields = defaults.objectValue
            for (key, value) in cached?["fields"].objectValue ?? [:] { fields[key] = value }
            restore(.object(fields))
            revision = cached?["revision"].intValue ?? model.detail["revision"].intValue
        }
        .onChange(of: values) { _, _ in remember() }
        .onChange(of: revision) { _, _ in remember() }
    }
    private func remember() {
        guard let revision, model.detail != .null else { return }
        let changed = values.objectValue.filter { defaults[$0.key] != $0.value }
        model.rememberAdminDraft(changed.isEmpty ? nil : ["fields": .object(changed), "revision": .int(Int64(revision))], key: key)
    }
}
