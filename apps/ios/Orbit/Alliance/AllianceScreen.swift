import SwiftUI

struct AllianceScreen: View {
    @EnvironmentObject private var game: GameStore
    @StateObject private var model = AllianceWorkspaceModel()
    @Environment(\.scenePhase) private var scenePhase
    var applicationID: String? = nil
    var allianceID: String? = nil
    var invitation: String? = nil
    var openDirectory = false

    var body: some View {
        Group {
            if model.loaded {
                if let applicationID {
                    AllianceApplicationDestination(model: model, applicationID: applicationID)
                } else if allianceID != nil || invitation != nil {
                    AlliancePublicPage(model: model, allianceID: allianceID, invitation: invitation)
                } else if openDirectory && model.detail == .null {
                    AllianceDirectory(model: model)
                } else {
                    AllianceHallScreen(model: model)
                }
            } else if model.needsRefresh {
                ContentUnavailableView {
                    Label("Alliance unavailable", systemImage: "person.3")
                } actions: {
                    Button("Try again") { Task { await model.refresh(game: game) } }
                }
            } else {
                ProgressView("Loading alliance").frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(OrbitPalette.background)
        .task(id: "\(game.player?.epoch ?? "")-\(game.revision)") { await model.refresh(game: game) }
        .onChange(of: game.communityRevision) { _, _ in
            model.confirmed(game.lastCommunityAction)
            Task { if !model.sending { await model.refresh(game: game) } }
        }
        .onChange(of: scenePhase) { previous, next in
            if previous != .active && next == .active && model.loaded {
                Task { await model.refresh(game: game) }
            }
        }
        .refreshable { await model.refresh(game: game) }
    }
}

struct AllianceLanding: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @State private var withdraw: JSONValue?
    @State private var discovering = false
    var body: some View {
        List {
            Section {
                VStack(alignment: .leading, spacing: 12) {
                    Image(systemName: "person.3.fill").font(.title2).foregroundStyle(OrbitPalette.gold)
                    Text("Find your alliance").font(.system(.title, design: .serif, weight: .semibold))
                    Text("Find commanders to build and explore with, or create an alliance of your own.")
                        .foregroundStyle(OrbitPalette.muted)
                    OrbitPrimaryButton(title: "Discover alliances", busy: false) { discovering = true }
                }.padding(.vertical, 10)
            }.listRowBackground(OrbitPalette.panel)
            NavigationLink { AllianceCreation(model: model) } label: {
                Label("Create an alliance", systemImage: "plus")
            }.listRowBackground(OrbitPalette.panel)
            if !model.notice.isEmpty { Text(model.notice).font(.subheadline).listRowBackground(Color.clear) }
            if !model.applications.isEmpty {
                Section("Your applications (\(model.applications.count)/5)") {
                    ForEach(model.applications, id: \.allianceRowID) { application in
                        VStack(alignment: .leading, spacing: 6) {
                            NavigationLink("[\(application.allianceText("alliance_tag"))]") {
                                AlliancePublicPage(model: model, allianceID: application.allianceText("alliance"))
                            }.font(.headline)
                            AllianceMarkdown(source: application.allianceText("text"))
                            Button("Withdraw application", role: .destructive) { withdraw = application }
                                .buttonStyle(.borderless).frame(minHeight: 44).disabled(model.busy)
                        }
                    }
                }.listRowBackground(OrbitPalette.panel)
            }
        }
        .allianceList("Alliance")
        .navigationDestination(isPresented: $discovering) { AllianceDirectory(model: model) }
        .alert("Withdraw application?", isPresented: Binding(get: { withdraw != nil }, set: { if !$0 { withdraw = nil } }), presenting: withdraw) { application in
            Button("Withdraw", role: .destructive) {
                Task { _ = await model.run(["type": "Withdraw", "application": application["id"]], game: game) }
            }
            Button("Cancel", role: .cancel) {}
        } message: { Text("Your application to [\($0.allianceText("alliance_tag"))] will be withdrawn.") }
    }
}

struct AllianceCreation: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var tag = ""
    init(model: AllianceWorkspaceModel) {
        self.model = model
        _name = State(initialValue: model.drafts["create-name"] ?? "")
        _tag = State(initialValue: model.drafts["create-tag"] ?? "")
    }
    var body: some View {
        Form {
            Section {
                TextField("Alliance name", text: $name)
                TextField("Alliance tag", text: $tag).textInputAutocapitalization(.characters).autocorrectionDisabled()
            } footer: { Text("Choose a name of 3–48 characters and a tag of 3–8 letters or numbers. The tag appears beside your members’ names.") }
            .listRowBackground(OrbitPalette.panel)
            Section {
                OrbitPrimaryButton(title: "Create alliance", busy: model.sending) {
                    Task {
                        if await model.run(["type": "Create", "name": .string(name.trimmingCharacters(in: .whitespacesAndNewlines)),
                                            "tag": .string(tag)], game: game) { dismiss() }
                    }
                }.disabled(model.busy || !AllianceRules.validIdentity(name: name, tag: tag))
            } footer: { Text("Creation is free. You’ll become the leader, and your pending applications will be withdrawn.") }
            .listRowBackground(Color.clear).listRowInsets(.init())
        }.allianceList("Create alliance").allianceKeyboard()
            .onChange(of: name) { _, value in model.drafts["create-name"] = value }
            .onChange(of: tag) { _, value in model.drafts["create-tag"] = value }
    }
}

extension View {
    func allianceKeyboard() -> some View {
        scrollDismissesKeyboard(.interactively).toolbar {
            ToolbarItemGroup(placement: .keyboard) {
                Spacer()
                Button("Done") {
                    UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
                }.accessibilityLabel("Dismiss keyboard")
            }
        }
    }
    func allianceList(_ title: String) -> some View {
        scrollContentBackground(.hidden).background(OrbitPalette.background)
            .navigationTitle(title).navigationBarTitleDisplayMode(.inline)
    }
}
