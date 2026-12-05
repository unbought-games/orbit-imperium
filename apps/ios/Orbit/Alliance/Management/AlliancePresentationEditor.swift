import SwiftUI

enum AdminPresentationPage: String, CaseIterable { case identity = "Visual identity", hall = "Hall", publicPage = "Public page", media = "Media library" }

@MainActor final class AdminArtworkEditor: ObservableObject {
    @Published var draft: JSONValue = .null
    @Published private(set) var saved: JSONValue = .null
    @Published private(set) var catalog: JSONValue = .null
    @Published private(set) var library: JSONValue = .null
    @Published private(set) var working = false
    @Published private(set) var failed = false
    @Published var notice = ""
    @Published var revision: Int?
    @Published private(set) var pending: Upload?
    private var repeatRowIDs: [RepeatFieldKey: [UUID]] = [:]
    private var alliance = ""
    private var binding: PlayerBinding?
    struct Upload { let id: String; let name: String; let data: Data }
    var changes: [JSONValue] { AlliancePresentationChange.edits(from: saved, to: draft) }
    var ready: [JSONValue] { library["media"].arrayValue.filter { $0["state"] == "ready" } }

    struct RepeatFieldKey: Hashable {
        let template: String
        let field: String
    }

    // Wire rows have no identity and duplicate rows are valid. Keep IDs only
    // for the lifetime of this draft, including when another editor view opens.
    func rowIDs(for field: RepeatFieldKey, count: Int) -> [UUID] {
        if let ids = repeatRowIDs[field], ids.count == count { return ids }
        let ids = (0..<count).map { _ in UUID() }
        repeatRowIDs[field] = ids
        return ids
    }

    func appendRow(_ row: JSONValue, field: RepeatFieldKey, array: Binding<JSONValue>) {
        let rows = array.wrappedValue.arrayValue
        repeatRowIDs[field] = rowIDs(for: field, count: rows.count) + [UUID()]
        array.wrappedValue = .array(rows + [row])
    }

    func rowBinding(_ id: UUID, field: RepeatFieldKey, array: Binding<JSONValue>) -> Binding<JSONValue> {
        Binding {
            guard let index = self.repeatRowIDs[field]?.firstIndex(of: id),
                  array.wrappedValue.arrayValue.indices.contains(index) else { return .null }
            return array.wrappedValue.arrayValue[index]
        } set: { next in
            var rows = array.wrappedValue.arrayValue
            guard let index = self.repeatRowIDs[field]?.firstIndex(of: id),
                  rows.indices.contains(index) else { return }
            if next == .null {
                self.repeatRowIDs[field]?.remove(at: index)
                rows.remove(at: index)
            } else {
                rows[index] = next
            }
            array.wrappedValue = .array(rows)
        }
    }

    func forget() {
        repeatRowIDs.removeAll()
        alliance = ""; binding = nil; draft = .null; saved = .null; catalog = .null; library = .null
        revision = nil; pending = nil; notice = ""; failed = false
    }

    func reset(_ detail: JSONValue) {
        repeatRowIDs.removeAll()
        saved = detail["presentation"]["editor"]; draft = saved; revision = detail["revision"].intValue
        notice = ""
    }

    func remember(in model: AllianceWorkspaceModel) {
        guard alliance == model.detail["summary"].allianceText("id"), model.can("EditProfile"), let revision else { return }
        let value: JSONValue? = changes.isEmpty ? nil : ["edits": .array(changes), "revision": .int(Int64(revision))]
        model.rememberAdminDraft(value, key: "presentation")
    }
    func load(model: AllianceWorkspaceModel, game: GameStore, force: Bool = false) async {
        let detail = model.detail
        let id = detail["summary"].allianceText("id")
        guard !id.isEmpty, detail["presentation"]["editor"] != .null, let player = game.player else { return }
        if id != alliance || binding != player {
            alliance = id; binding = player; catalog = .null; library = .null; pending = nil; reset(detail)
        } else if changes.isEmpty { reset(detail) }
        if changes.isEmpty, let cached = model.adminDraft("presentation") {
            draft = AlliancePresentationChange.applying(cached["edits"].arrayValue, to: saved)
            revision = cached["revision"].intValue
        }
        guard force || catalog == .null || library == .null else { return }
        failed = false
        do {
            let catalog = try await game.request("/v1/alliance-presentation/catalog", query: [.init(name: "alliance", value: id)])
            let library = try await game.allianceMedia(alliance: id, action: ["type": "List"])
            try Task.checkCancellation()
            guard game.player == player, alliance == id else { return }
            guard case .array = catalog["templates"], case .array = library["media"] else {
                throw OrbitFailure.invalid("ios.alliance.editor.catalog", "Catalog omitted templates or media library omitted images")
            }
            self.catalog = catalog; self.library = library
        } catch is CancellationError {} catch {
            failed = true; game.report(error, operation: "Load alliance presentation editor")
        }
    }

    func save(_ model: AllianceWorkspaceModel, game: GameStore) async {
        guard !working, !changes.isEmpty, model.can("EditProfile"), binding == game.player,
              model.detail["summary"].allianceText("id") == alliance, revision == model.detail["revision"].intValue else { return }
        working = true; defer { working = false }
        if await model.adminCommand("SavePresentation", ["edits": .array(changes)], game: game, revision: revision) {
            reset(model.detail); remember(in: model); notice = "Presentation saved."
        }
    }
    func upload(_ upload: Upload, game: GameStore) async {
        guard !working, let limit = catalog["max_file_bytes"].intValue, alliance != "", game.player == binding else { return }
        let id = alliance
        guard limit > 0, !upload.data.isEmpty, upload.data.count <= limit else {
            let message = limit == 0 ? "New uploads are disabled on this server." : "Choose a nonempty image no larger than \(ByteCountFormatter.string(fromByteCount: Int64(limit), countStyle: .file))."
            game.report(OrbitFailure(site: "ios.alliance.media.size", message: message, detail: "Upload has \(upload.data.count) bytes; server limit \(limit)"), operation: "Choose alliance artwork")
            return
        }
        pending = upload; working = true; notice = ""; defer { working = false }
        do {
            _ = try await game.allianceMedia(alliance: id, action: ["type": "Begin", "media_id": .string(upload.id), "filename": .string(upload.name), "bytes": .int(Int64(upload.data.count))])
            let result = try await game.uploadAllianceMedia(alliance: id, id: upload.id, data: upload.data)
            guard game.player == binding, alliance == id else { return }
            guard result["media"].arrayValue.contains(where: { $0.allianceText("id") == upload.id && $0["state"] == "ready" }) else {
                throw OrbitFailure.invalid("ios.alliance.media.upload", "Server response lacked the uploaded ready image")
            }
            library = try await game.allianceMedia(alliance: id, action: ["type": "List"])
            pending = nil; notice = "Image ready to use."
        } catch is CancellationError {} catch {
            if let failure = error as? OrbitFailure, [400, 413, 422].contains(failure.status ?? 0) {
                _ = try? await game.allianceMedia(alliance: id, action: ["type": "Delete", "media_id": .string(upload.id)])
                pending = nil
            }
            game.report(error, operation: "Upload alliance artwork")
        }
    }
    func remove(_ id: String, game: GameStore) async {
        guard !working, !used(id), game.player == binding else { return }
        working = true; defer { working = false }
        do {
            _ = try await game.allianceMedia(alliance: alliance, action: ["type": "Delete", "media_id": .string(id)])
            library = try await game.allianceMedia(alliance: alliance, action: ["type": "List"])
            notice = "Image removed."
        } catch is CancellationError {} catch { game.report(error, operation: "Remove alliance artwork") }
    }
    func usage(_ id: String) -> [String] {
        let persisted = AlliancePresentationChange.placements(of: id, in: saved)
        let unsaved = AlliancePresentationChange.placements(of: id, in: draft).filter { !persisted.contains($0) }
        return persisted + unsaved.map { $0 + " (unsaved)" }
    }
    func used(_ id: String) -> Bool {
        AlliancePresentationChange.mediaUsed(id, in: saved) || AlliancePresentationChange.mediaUsed(id, in: draft)
    }
}

extension Binding where Value == JSONValue {
    func adminField(_ key: String) -> Self {
        Binding { wrappedValue[key] } set: { wrappedValue = wrappedValue.replacingAdminField(key, $0) }
    }
    var adminString: Binding<String> {
        Binding<String> { wrappedValue.stringValue ?? "" } set: { wrappedValue = .string($0) }
    }
}

struct AdminPresentationEditor: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @ObservedObject var editor: AdminArtworkEditor
    let page: AdminPresentationPage
    @EnvironmentObject private var game: GameStore
    private var authorized: Bool { model.can("EditProfile") && model.detail["presentation"]["editor"] != .null }
    var body: some View {
        AdminForm {
            if !authorized { AdminAccessLost() }
            else if editor.failed {
                Button("Reload customization") { Task { await editor.load(model: model, game: game, force: true) } }
            } else if editor.catalog == .null || editor.library == .null {
                ProgressView("Loading customization")
            } else {
                switch page {
                case .identity:
                    AdminIdentityFields(editor: editor, summary: model.detail["summary"])
                case .hall:
                    Section {
                        AdminTextField(label: "Welcome message", text: $editor.draft.adminField("hall").adminField("welcome_markdown").adminString, limit: 8000, multiline: true)
                        AdminTextField(label: "Community links", text: $editor.draft.adminField("hall").adminField("community_markdown").adminString, limit: 4000, multiline: true)
                    } footer: { Text("Only members see this Markdown.") }
                    AdminImagePlacement(label: "Hall background", value: $editor.draft.adminField("hall").adminField("background"), editor: editor)
                case .publicPage: AdminTemplateFields(editor: editor)
                case .media: AdminMediaLibrary(editor: editor)
                }
                if page != .media {
                    Section {
                        if !editor.changes.isEmpty {
                            Button("Save presentation") { Task { await editor.save(model, game: game) } }
                                .disabled(editor.working || model.busy || editor.revision != model.detail["revision"].intValue)
                            AdminConfirm(title: "Discard edits", message: "Restore the saved presentation and discard your unsaved artwork and text changes?") { editor.reset(model.detail); editor.remember(in: model) }
                        }
                        NavigationLink("Preview public page") { AlliancePublicPresentation(data: preview).navigationTitle("Public page preview") }
                        if page == .publicPage, let player = game.player {
                            NavigationLink("Published recruitment image") { AdminRecruitmentCard(path: "\(player.base)/alliances/\(model.detail["summary"].allianceText("id"))/image", name: model.detail["summary"].allianceText("tag")) }
                        }
                        NavigationLink("Manage uploaded images") { AdminPresentationEditor(model: model, editor: editor, page: .media) }
                    }
                    AdminVersionCheck(model: model, revision: $editor.revision) { editor.reset(model.detail); editor.remember(in: model) }
                }
                if !editor.notice.isEmpty { Text(editor.notice).font(.footnote).foregroundStyle(.secondary) }
            }
        }.allianceList(page.rawValue).disabled(editor.working && page != .media)
            .task(id: authorized ? model.detail["summary"].allianceText("id") : "") {
                if authorized { await editor.load(model: model, game: game) }
            }.onDisappear { editor.remember(in: model) }
            .onChange(of: model.detail["revision"]) { _, _ in
                if editor.changes.isEmpty { editor.reset(model.detail); editor.remember(in: model) }
            }
    }
    private var preview: JSONValue {
        let identity = AdminIdentityFields.appearance(identity: editor.draft["identity"], catalog: editor.catalog)
        let template = editor.draft.allianceText("active_template")
        return ["summary": model.detail["summary"].replacingAdminField("visual_identity", identity),
                "public_text": model.detail["public_text"], "universe_name": .string(game.universeName),
                "presentation": ["schema_version": 1, "identity": identity, "template_id": .string(template),
                    "document": editor.draft["templates"][template] == .null ? ["schema_version": 1, "content": [:]] : editor.draft["templates"][template]]]
    }
}
