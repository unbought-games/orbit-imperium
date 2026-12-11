import SwiftUI

struct AdminSettings: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @StateObject private var artwork = AdminArtworkEditor()
    var body: some View {
        if model.loaded && model.detail == .null {
            AllianceLanding(model: model)
        } else {
            settings
        }
    }

    private var settings: some View {
        AdminForm {
            if model.can("EditProfile") {
                Section("Alliance") {
                    NavigationLink("Profile") { AdminProfile(model: model) }
                    if model.detail["presentation"]["editor"] != .null {
                        ForEach(AdminPresentationPage.allCases, id: \.self) { page in
                            NavigationLink(page.rawValue) { AdminPresentationEditor(model: model, editor: artwork, page: page) }
                        }
                    }
                }
            }
            if model.can("ManageRecruitment") {
                Section("Recruitment") {
                    NavigationLink("Joining rules and preferences") { AdminRecruitment(model: model) }
                    NavigationLink("Invitations") { AdminInvitations(model: model) }
                }
            }
            let leader = model.detail["leader"].stringValue == game.player?.player
            Section {
                NavigationLink(leader ? "Leadership" : "Membership") { AdminMembership(model: model) }
            }
        }.allianceList("Alliance settings")
            .onChange(of: model.can("EditProfile")) { _, canEdit in if !canEdit { artwork.forget() } }
            .onChange(of: model.detail["summary"]["id"]) { _, _ in artwork.forget() }
    }
}

struct AdminTextField: View {
    let label: String
    @Binding var text: String
    var limit: Int
    var multiline = false
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label).font(.caption).foregroundStyle(.secondary)
            TextField(label, text: $text, axis: multiline ? .vertical : .horizontal)
                .lineLimit(multiline ? 3...10 : 1...1)
                .accessibilityLabel(label)
                .onChange(of: text) { _, value in
                    if value.unicodeScalars.count > limit { text = String(value.unicodeScalars.prefix(limit)) }
                }
        }.padding(.vertical, 3)
    }
}

private struct AdminProfile: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var tag = ""
    @State private var introduction = ""
    @State private var revision: Int?
    var body: some View {
        AdminForm {
            if !model.can("EditProfile") { AdminAccessLost() }
            else {
                Section {
                    AdminTextField(label: "Alliance name", text: $name, limit: 48)
                    AdminTextField(label: "Alliance tag", text: $tag, limit: 8).textInputAutocapitalization(.characters).autocorrectionDisabled()
                } footer: { Text("Use 3–8 letters or numbers for the tag.") }
                Section {
                    AdminTextField(label: "Public introduction", text: $introduction, limit: 8000, multiline: true)
                } footer: { Text("Basic Markdown supported.") }
                AdminVersionCheck(model: model, revision: $revision, reload: reset)
                Button("Save profile") {
                    Task {
                        if await model.adminCommand("Update", ["name": .string(name), "tag": .string(tag), "public_text": .string(introduction),
                            "recruitment": model.detail["summary"]["recruitment"]], game: game, revision: revision) { model.rememberAdminDraft(nil, key: "profile"); dismiss() }
                    }
                }.disabled(model.busy || !AllianceRules.validIdentity(name: name, tag: tag) || revision != model.detail["revision"].intValue)
            }
        }.allianceList("Profile")
            .modifier(AdminDraftForm(model: model, key: "profile", values: ["name": .string(name), "tag": .string(tag), "public_text": .string(introduction)],
                defaults: ["name": model.detail["summary"]["name"], "tag": model.detail["summary"]["tag"], "public_text": model.detail["public_text"]], revision: $revision) { fields in
                    name = fields.allianceText("name"); tag = fields.allianceText("tag"); introduction = fields.allianceText("public_text")
                })
    }
    private func reset() {
        name = model.detail["summary"].allianceText("name"); tag = model.detail["summary"].allianceText("tag")
        introduction = model.detail.allianceText("public_text"); revision = model.detail["revision"].intValue
    }
}

private struct AdminRecruitment: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @State private var joining = ""
    @State private var listed = false
    @State private var languages: Set<String> = []
    @State private var beginners = ""
    @State private var activity = ""
    @State private var revision: Int?
    @State private var notice = ""
    private var summary: JSONValue { model.detail["summary"] }
    private var profile: JSONValue { summary["recruitment_profile"] }
    var body: some View {
        AdminForm {
            if !model.can("ManageRecruitment") { AdminAccessLost() }
            else {
                Section("Joining rules") {
                    Picker("Recruitment", selection: $joining) {
                        Text("Open · instant joining").tag("Open")
                        Text("Application · approval required").tag("Application")
                        Text("Closed").tag("Closed")
                    }
                    Button("Save joining rules") { save(joiningRules: true) }.disabled(joining == summary.allianceText("recruitment") || blocked)
                }
                Section {
                    Toggle("List in recruitment directory", isOn: $listed)
                    NavigationLink {
                        AdminForm {
                            ForEach(Set(AllianceSearch.languages.keys).union(languages).sorted(), id: \.self) { code in
                                Toggle(AllianceSearch.languages[code] ?? code, isOn: Binding {
                                    languages.contains(code)
                                } set: { on in
                                    if on { languages.insert(code) } else { languages.remove(code) }
                                }).disabled(!languages.contains(code) && languages.count >= 12)
                            }
                        }.allianceList("Languages")
                    } label: { LabeledContent("Languages", value: languages.isEmpty ? "Any" : "\(languages.count)") }
                    preference("New players", values: AllianceSearch.experiences, binding: $beginners)
                    preference("Activity", values: AllianceSearch.activities, binding: $activity)
                    Button("Save preferences") { save(joiningRules: false) }.disabled(blocked)
                } header: { Text("Discovery and preferences") } footer: { Text("Closed alliances are hidden from discovery. Your public link still works.") }
                AdminVersionCheck(model: model, revision: $revision, reload: reset)
                if !notice.isEmpty { Text(notice).foregroundStyle(.secondary) }
            }
        }.allianceList("Recruitment")
            .modifier(AdminDraftForm(model: model, key: "recruitment", values: form, defaults: defaults, revision: $revision) { fields in
                joining = fields.allianceText("joining"); listed = fields["listed"] == true
                languages = fields.adminStrings("languages"); beginners = fields.allianceText("beginners"); activity = fields.allianceText("activity")
            })
    }
    private var form: JSONValue {
        ["joining": .string(joining), "listed": .bool(listed), "languages": .array(languages.sorted().map(JSONValue.string)), "beginners": .string(beginners), "activity": .string(activity)]
    }
    private var defaults: JSONValue {
        ["joining": summary["recruitment"], "listed": .bool(profile["listed"] == true), "languages": .array(profile.adminStrings("languages").sorted().map(JSONValue.string)),
         "beginners": .string(profile.allianceText("beginners")), "activity": .string(profile.allianceText("activity"))]
    }
    private var blocked: Bool { model.busy || revision != model.detail["revision"].intValue }
    private func preference(_ title: String, values: [String:String], binding: Binding<String>) -> some View {
        Picker(title, selection: binding) {
            Text("Not specified").tag("")
            ForEach(values.keys.sorted(), id: \.self) { key in Text(values[key] ?? key).tag(key) }
        }
    }
    private func reset() {
        joining = summary.allianceText("recruitment"); listed = profile["listed"] == true
        languages = profile.adminStrings("languages"); beginners = profile.allianceText("beginners"); activity = profile.allianceText("activity")
        revision = model.detail["revision"].intValue; notice = ""
    }
    private func save(joiningRules: Bool) {
        Task {
            let ok: Bool
            if joiningRules {
                ok = await model.adminCommand("Update", ["name": summary["name"], "tag": summary["tag"], "public_text": model.detail["public_text"],
                    "recruitment": .string(joining)], game: game, revision: revision)
            } else {
                let profile: JSONValue = ["listed": .bool(listed),
                    "languages": languages.isEmpty ? .null : .array(languages.sorted().map(JSONValue.string)),
                    "beginners": beginners.nonemptyAdmin.map(JSONValue.string) ?? .null, "activity": activity.nonemptyAdmin.map(JSONValue.string) ?? .null]
                ok = await model.adminCommand("SetRecruitmentProfile", ["profile": profile], game: game, revision: revision)
            }
            if ok {
                revision = model.detail["revision"].intValue
                notice = joiningRules ? "Joining rules saved." : "Recruitment preferences saved."
            }
        }
    }
}

private struct AdminMembership: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    @State private var successor = ""
    private var name: String { model.detail["summary"].allianceText("name") }
    var body: some View {
        if model.loaded && model.detail == .null {
            AllianceLanding(model: model)
        } else {
            membership
        }
    }

    private var membership: some View {
        AdminForm {
            if model.detail == .null { AdminAccessLost() }
            else if model.detail.allianceText("leader") == game.player?.player {
                let members = model.detail["members"].arrayValue.filter { $0["player"] != model.detail["leader"] }
                    .sorted { $0.allianceText("username").localizedStandardCompare($1.allianceText("username")) == .orderedAscending }
                Section {
                    if members.isEmpty { Text("Another member must join before you can transfer leadership.").foregroundStyle(.secondary) }
                    else {
                        Picker("New leader", selection: $successor) {
                            Text("Choose member").tag("")
                            ForEach(members.map(\.alliancePlayerID), id: \.self) { id in
                                Text(members.first { $0.alliancePlayerID == id }?.allianceText("username") ?? "").tag(id)
                            }
                        }
                        if let candidate = members.first(where: { $0.alliancePlayerID == successor }) {
                            AdminConfirm(title: "Transfer leadership", message: "\(candidate.allianceText("username")) will immediately take command of \(name). You will become a regular member.") {
                                submit("Transfer", fields: ["player": .string(successor)])
                            }
                        }
                    }
                } header: { Text("Leadership") }
                Section {
                    AdminConfirm(title: "Disband alliance", message: "Permanently disband \(name), remove all members, and delete its private board and applications? This cannot be undone.") { submit("Disband") }
                }
            } else {
                let count = model.detail["war_departure_count"].intValue ?? 0
                let consequence = count == 0 ? "" : " You have \(count) outbound \(count == 1 ? "attack" : "attacks") that will lose war protection and can count toward a bashing ban."
                AdminConfirm(title: "Leave alliance", message: "Leave \(name) and give up access to its private board and roster?" + consequence) { submit("Leave") }
            }
        }.disabled(model.busy).allianceList(model.detail.allianceText("leader") == game.player?.player ? "Leadership" : "Membership")
    }
    private func submit(_ type: String, fields: [String: JSONValue] = [:]) {
        Task {
            // The Hall owns navigation when membership ends. Popping here can dismiss the Alliance tab's root.
            if await model.adminCommand(type, fields, game: game), type == "Transfer" { dismiss() }
        }
    }
}
