import SwiftUI

struct AdminRoles: View {
    @ObservedObject var model: AllianceWorkspaceModel
    var body: some View {
        AdminForm {
            if model.can("ManageRoles") || model.can("AssignRoles") {
                Section {
                    AdminRows(items: model.detail["roles"].arrayValue) { role in
                        NavigationLink {
                            AdminRoleEditor(model: model, roleID: role.allianceText("id"))
                        } label: {
                            HStack {
                                Text(role.allianceText("name"))
                                if role["is_default"] == true { Spacer(); Text("Default").foregroundStyle(.secondary) }
                            }
                        }
                    }
                } footer: { Text("Members inherit the default role and every additional role assigned to them.") }
                if model.can("ManageRoles") {
                    NavigationLink { AdminRoleEditor(model: model, roleID: nil) } label: { Label("Create role", systemImage: "plus") }
                }
            } else { AdminAccessLost() }
        }.allianceList("Roles")
    }
}

private struct AdminRoleEditor: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let roleID: String?
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var allowed: Set<String> = []
    @State private var grants: Set<String> = []
    @State private var revision: Int?
    private var draftKey: String { "role/" + (roleID ?? "new") }
    private var role: JSONValue { model.detail["roles"].arrayValue.first { $0.allianceText("id") == roleID } ?? .null }
    private var editable: Bool { model.can("ManageRoles") && AllianceAuthority.canEdit(role, detail: model.detail) }
    private var authorized: Bool { (model.can("ManageRoles") || model.can("AssignRoles")) && (roleID == nil || role != .null) }
    private var dependencyOK: Bool { AllianceAuthority.dependencies(allowed) && AllianceAuthority.dependencies(grants) }
    private var validName: Bool {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        return (1...48).contains(trimmed.unicodeScalars.count) && trimmed.lowercased() != "leader" &&
            !model.detail["roles"].arrayValue.contains { $0.allianceText("id") != roleID && $0.allianceText("name").lowercased() == trimmed.lowercased() }
    }
    var body: some View {
        AdminForm {
            if !authorized { AdminAccessLost() }
            else if editable {
                Section("Role name") { TextField("Name", text: $name) }
                Section {
                    ForEach(AllianceAuthority.permissions, id: \.0) { key, title in
                        DisclosureGroup {
                            Toggle("Allow", isOn: choice($allowed, key))
                                .accessibilityLabel("Allow \(title)")
                            Toggle("Delegate", isOn: choice($grants, key))
                                .accessibilityLabel("Delegate \(title)")
                        } label: {
                            VStack(alignment: .leading, spacing: 3) {
                                Text(title)
                                Text([allowed.contains(key) ? "Allowed" : nil, grants.contains(key) ? "Can delegate" : nil].compactMap { $0 }.joined(separator: " · ").nonemptyAdmin ?? "Off")
                                    .font(.caption).foregroundStyle(.secondary)
                            }
                        }.disabled(!model.detail.adminStrings("grantable_permissions").contains(key))
                    }
                } header: { Text("Permissions") } footer: { Text("Allow lets a member act. Delegate lets a member give that permission to others through role management.") }
                if !dependencyOK {
                    Text("Member activity requires roster access. Application decisions require access to view applications. Set each dependency for both Allow and Delegate where needed.")
                }
                if !name.isEmpty && !validName { Text("Choose a unique name of up to 48 characters. Leader is reserved.") }
                AdminVersionCheck(model: model, revision: $revision, reload: reset)
                Button(roleID == nil ? "Create role" : "Save role") {
                    Task {
                        let fields: [String: JSONValue] = ["role": roleID.map(JSONValue.string) ?? .null, "name": .string(name),
                            "permissions": .array(allowed.sorted().map(JSONValue.string)), "grantable_permissions": .array(grants.sorted().map(JSONValue.string))]
                        if await model.adminCommand("SaveRole", fields, game: game, revision: revision) { model.rememberAdminDraft(nil, key: draftKey); dismiss() }
                    }
                }.disabled(!dependencyOK || !validName || model.busy || revision != model.detail["revision"].intValue)
                if roleID != nil && role["is_default"] != true {
                    AdminConfirm(title: "Delete role", message: "Remove \(role.allianceText("name")) from every member who holds this role?") {
                        Task { if await model.adminCommand("DeleteRole", ["role": role["id"]], game: game, revision: revision) { model.rememberAdminDraft(nil, key: draftKey); dismiss() } }
                    }.disabled(model.busy || revision != model.detail["revision"].intValue)
                }
            } else {
                Section(role.allianceText("name")) {
                    ForEach(AllianceAuthority.permissions, id: \.0) { key, title in
                        if role.adminStrings("permissions").contains(key) || role.adminStrings("grantable_permissions").contains(key) {
                            LabeledContent(title, value: [role.adminStrings("permissions").contains(key) ? "Allow" : nil, role.adminStrings("grantable_permissions").contains(key) ? "Delegate" : nil].compactMap { $0 }.joined(separator: ", "))
                        }
                    }
                    if role.adminStrings("permissions").isEmpty && role.adminStrings("grantable_permissions").isEmpty { Text("No permissions").foregroundStyle(.secondary) }
                }
            }
        }.allianceList(roleID == nil ? "New role" : role.allianceText("name"))
            .modifier(AdminDraftForm(model: model, key: draftKey, values: fields(name, allowed, grants),
                defaults: fields(role.allianceText("name"), role.adminStrings("permissions"), role.adminStrings("grantable_permissions")), revision: $revision) { value in
                    name = value.allianceText("name"); allowed = value.adminStrings("permissions"); grants = value.adminStrings("grants")
                })
    }
    private func fields(_ name: String, _ allowed: Set<String>, _ grants: Set<String>) -> JSONValue {
        ["name": .string(name), "permissions": .array(allowed.sorted().map(JSONValue.string)), "grants": .array(grants.sorted().map(JSONValue.string))]
    }
    private func reset() {
        name = role.allianceText("name"); allowed = role.adminStrings("permissions"); grants = role.adminStrings("grantable_permissions")
        revision = model.detail["revision"].intValue
    }
}

private func choice(_ set: Binding<Set<String>>, _ value: String) -> Binding<Bool> {
    Binding { set.wrappedValue.contains(value) } set: { on in
        if on { set.wrappedValue.insert(value) } else { set.wrappedValue.remove(value) }
    }
}

extension String {
    var nonemptyAdmin: String? { isEmpty ? nil : self }
}

struct AdminVersionCheck: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @Binding var revision: Int?
    let reload: () -> Void
    var body: some View {
        if revision != nil && revision != model.detail["revision"].intValue {
            Section {
                Text("The alliance changed while you were editing. Reload the saved values or keep your edits before saving.")
                Button("Reload saved values", action: reload)
                Button("Keep my edits") { revision = model.detail["revision"].intValue }
            }
        }
    }
}

struct AllianceMemberActions: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let member: JSONValue
    @EnvironmentObject private var game: GameStore
    var body: some View {
        if let player = game.player?.player,
           AllianceAuthority.canAffect(member, detail: model.detail, player: player),
           model.can("AssignRoles") || (model.can("KickMembers") && player != member.allianceText("player")) {
            NavigationLink {
                AdminMemberEditor(model: model, playerID: member.allianceText("player"))
            } label: {
                Image(systemName: "ellipsis.circle").frame(width: 44, height: 44)
            }.buttonStyle(.borderless).accessibilityLabel("Manage \(member.allianceText("username"))")
        }
    }
}

private struct AdminMemberEditor: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let playerID: String
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    @State private var selected: Set<String> = []
    @State private var revision: Int?
    private var member: JSONValue { model.detail["members"].arrayValue.first { $0.allianceText("player") == playerID } ?? .null }
    private var roles: [JSONValue] { model.detail["roles"].arrayValue.filter { $0["is_default"] != true } }
    var body: some View {
        AdminForm {
            if let actor = game.player?.player, AllianceAuthority.canAffect(member, detail: model.detail, player: actor) {
                if model.can("AssignRoles") {
                    Section {
                        AdminRows(items: roles) { role in
                            Toggle(role.allianceText("name"), isOn: choice($selected, role.allianceText("id")))
                                .disabled(!AllianceAuthority.canEdit(role, detail: model.detail))
                        }
                        if roles.isEmpty { Text("No additional roles available.").foregroundStyle(.secondary) }
                    } header: { Text("Additional roles") } footer: { Text("The default membership permissions always apply.") }
                    AdminVersionCheck(model: model, revision: $revision, reload: reset)
                    Button("Save roles") {
                        Task {
                            if await model.adminCommand("AssignRoles", ["player": .string(playerID), "roles": .array(selected.sorted().map(JSONValue.string))], game: game, revision: revision) { dismiss() }
                        }
                    }.disabled(model.busy || revision != model.detail["revision"].intValue || selected == assigned)
                }
                if model.can("KickMembers") && playerID != actor {
                    AdminConfirm(title: "Remove member", message: "\(member.allianceText("username")) will immediately lose access to \(model.detail["summary"].allianceText("name")).") {
                        Task { if await model.adminCommand("Kick", ["player": .string(playerID)], game: game) { dismiss() } }
                    }.disabled(model.busy)
                }
            } else { AdminAccessLost() }
        }.allianceList(member.allianceText("username").nonemptyAdmin ?? "Member")
            .modifier(AdminDraftForm(model: model, key: "assign/" + playerID, values: ["roles": .array(selected.sorted().map(JSONValue.string))],
                defaults: ["roles": .array(assigned.sorted().map(JSONValue.string))], revision: $revision) { selected = $0.adminStrings("roles") })
    }
    private var assigned: Set<String> { member.adminStrings("roles").intersection(roles.map { $0.allianceText("id") }) }
    private func reset() { selected = assigned; revision = model.detail["revision"].intValue }
}
