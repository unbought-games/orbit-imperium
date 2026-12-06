import SwiftUI

struct EmpireIdentityActions: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.scenePhase) private var scenePhase
    var onDisplay: (JSONValue) -> Void = { _ in }
    @State private var display: JSONValue = .null
    @State private var generation = 0
    private var appearance: JSONValue { display["insignia"] }

    var body: some View {
        HStack(spacing: 0) {
            NavigationLink {
                EmpireEmblemEditor { generation += 1 }
            } label: {
                if appearance != .null {
                    AllianceCrest(summary: ["visual_identity": ["crest": ["recipe": appearance["recipe"], "appearance": appearance]]], size: 25)
                        .frame(width: 44, height: 44)
                } else {
                    Image(systemName: "shield")
                        .overlay { Image(systemName: "plus").font(.system(size: 8, weight: .bold)) }
                        .frame(width: 44, height: 44)
                }
            }
            .accessibilityLabel(appearance == .null ? "Create your empire emblem" : "Edit your empire emblem")
            NavigationLink { EmpireNameEditor() } label: {
                Image(systemName: "pencil").frame(width: 44, height: 44)
            }
            .accessibilityLabel("Rename empire")
            EmpireBriefingLink()
        }
        .font(.system(size: 19, weight: .medium))
        .foregroundStyle(OrbitPalette.ice)
        .task(id: "\(game.player?.player ?? "")/\(game.communityRevision)/\(generation)/\(scenePhase == .active)") {
            guard scenePhase == .active, let player = game.player else { return }
            while !Task.isCancelled {
                var delay = 30.0
                do {
                    let response = try await game.read("player-profiles", fields: ["source": ["type": "SelfAccount"]],
                                                       headers: ["X-Orbit-Insignia": "5", "X-Orbit-Identity": "1", "X-Orbit-Alliance-Presentation": "1"])
                    try Task.checkCancellation()
                    guard let result = response["players"].arrayValue.first(where: { $0["player"].stringValue == player.player }) else {
                        throw OrbitFailure.invalid("ios.empire.identity.self", "SelfAccount response omitted the current player")
                    }
                    if result != display { display = result; onDisplay(result) }
                    if let expires = result["expires_at"].intValue { delay = max(1, min(60, Double(expires) - game.serverNow.timeIntervalSince1970)) }
                } catch {
                    if !Task.isCancelled && display == .null { game.report(error, operation: "Load empire identity") }
                }
                do { try await Task.sleep(for: .seconds(delay)) } catch { return }
            }
        }
    }
}

private struct EmpireNameEditor: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    @FocusState private var focused: Bool
    @State private var profile: JSONValue?
    @State private var name = ""
    @State private var working = false
    @State private var failed = false
    @State private var retry = 0
    @State private var conflict = false

    private var validation: String? {
        if name.unicodeScalars.count > 60 { return "Use 60 characters or fewer." }
        let invalid = name.unicodeScalars.contains { scalar in
            scalar.properties.generalCategory == .control || (0x202A...0x202E).contains(scalar.value) || (0x2066...0x2069).contains(scalar.value)
        }
        return invalid ? "Use plain text without control characters." : nil
    }

    var body: some View {
        Form {
            if let profile {
                if profile["owner"] == true, profile["closed"] == false, profile["removed"] == false {
                    Section {
                        TextField("Empire name", text: $name)
                            .focused($focused).submitLabel(.done)
                            .onSubmit { if canSave { Task { await save() } } }
                        if let validation { Text(validation) }
                        if conflict { Text("The saved profile changed. Review your name before applying it to the refreshed profile.") }
                    } footer: { Text("\(name.unicodeScalars.count) / 60 characters · Leave blank to use Empire.") }
                    .listRowBackground(OrbitPalette.panel)
                    Section {
                        Button(working ? "Saving…" : "Save name") { Task { await save() } }.disabled(!canSave)
                    }.listRowBackground(OrbitPalette.panel)
                } else { Text("Identity editing is unavailable for this empire.").listRowBackground(OrbitPalette.panel) }
            } else if failed {
                Button("Reload empire profile") { retry += 1 }.listRowBackground(OrbitPalette.panel)
            } else {
                ProgressView("Loading empire profile").listRowBackground(OrbitPalette.panel)
            }
        }
        .fleetList().navigationTitle("Rename empire").navigationBarTitleDisplayMode(.inline)
        .task(id: retry) { await load(keepDraft: conflict) }
    }

    private var canSave: Bool {
        validation == nil && !failed && !working && !game.pendingCommand && !game.isSubmitting && profile != nil
    }

    private func load(keepDraft: Bool) async {
        guard let player = game.player else { return }
        failed = false
        do {
            let reply = try await game.request("/v1/empire-profiles/\(player.player)",
                                               query: [.init(name: "library", value: "false")],
                                               headers: ["X-Orbit-Identity": "1"])
            try Task.checkCancellation()
            guard game.player == player, reply["player"].stringValue == player.player,
                  reply["epoch"].stringValue == player.epoch, reply["revision"].intValue != nil else {
                throw OrbitFailure.invalid("ios.empire.identity.profile", "Profile player, epoch or revision did not match the editor")
            }
            profile = reply
            if !keepDraft { name = reply["identity"].allianceText("name"); focused = true }
        } catch {
            if !Task.isCancelled { failed = true; profile = nil; game.report(error, operation: "Read empire profile for name editing") }
        }
    }

    private func save() async {
        guard canSave, let profile, let revision = profile["revision"].intValue else { return }
        working = true
        defer { working = false }
        let base: JSONValue = profile["identity"] == .null ? ["name": "", "tagline": "", "title_id": "commander"] : profile["identity"]
        do {
            try await game.updateIdentity(base.replacingAdminField("name", .string(name)), revision: revision)
            dismiss()
        } catch {
            if let error = error as? OrbitFailure, error.status == 409 {
                conflict = true
                await load(keepDraft: true)
            } else { game.report(error, operation: "Save empire name") }
        }
    }
}
