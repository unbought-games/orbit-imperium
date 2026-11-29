import SwiftUI
import PhotosUI
import UniformTypeIdentifiers

struct AdminMediaLibrary: View {
    @ObservedObject var editor: AdminArtworkEditor
    @EnvironmentObject private var game: GameStore
    @State private var importer = false
    @State private var photo: PhotosPickerItem?
    @State private var preparing = false
    private var media: [JSONValue] { editor.library["media"].arrayValue }
    private var limit: Int { editor.catalog["max_file_bytes"].intValue ?? 0 }
    private var busy: Bool { preparing || editor.working }
    var body: some View {
        Section {
            if let pending = editor.pending, !busy {
                Button("Retry uploading \(pending.name)") { Task { await editor.upload(pending, game: game) } }
            }
            if limit > 0 {
                PhotosPicker(selection: $photo, matching: .images, preferredItemEncoding: .compatible) {
                    Label("Choose from Photos", systemImage: "photo.on.rectangle")
                }
                Button { importer = true } label: { Label("Choose image file", systemImage: "folder") }
            } else { Text("New image uploads are disabled on this server.").foregroundStyle(.secondary) }
            if busy { ProgressView("Updating artwork") }
        } header: { Text("Upload artwork") } footer: {
            if limit > 0 { Text("PNG, JPEG, WebP or GIF. Up to \(size(limit)) per image.") }
        }.disabled(busy)
        Section {
            if media.isEmpty { ContentUnavailableView("No uploaded images", systemImage: "photo") }
            AdminRows(items: media) { item in
                let id = item.allianceText("id")
                DisclosureGroup {
                    if item["state"] == "ready" {
                        AllianceArtwork(universe: game.player?.universe ?? "", placement: AlliancePresentationChange.placement(id))
                            .frame(height: 130).clipShape(RoundedRectangle(cornerRadius: 8))
                    }
                    let locations = editor.usage(id)
                    if !locations.isEmpty {
                        Text("Used by " + locations.joined(separator: ", ")).font(.subheadline)
                        Text("Remove it from these locations and save before deleting.").font(.footnote).foregroundStyle(.secondary)
                    }
                    AdminConfirm(title: "Delete image", message: "Permanently remove \(item.allianceText("filename")) from the alliance library?") {
                        Task { await editor.remove(id, game: game) }
                    }.disabled(busy || editor.used(id))
                } label: {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(item.allianceText("filename"))
                        Text("\(size(max(item["declared_bytes"].intValue ?? 0, item["receipt"]["bytes"].intValue ?? 0))) · \(editor.used(id) ? "In use" : item["state"] == "ready" ? "Private" : item.allianceText("state").capitalized)")
                            .font(.footnote).foregroundStyle(.secondary)
                    }
                }
            }
        } header: { Text("Library") } footer: {
            let bytes = media.reduce(0) { $0 + max($1["declared_bytes"].intValue ?? 0, $1["receipt"]["bytes"].intValue ?? 0) }
            Text("\(media.count) of \(editor.library["max_count"].intValue ?? 0) images · \(size(bytes)) of \(size(editor.library["max_total_bytes"].intValue ?? 0))")
        }
        .fileImporter(isPresented: $importer, allowedContentTypes: [.png, .jpeg, .webP, .gif]) { result in
            Task {
                do {
                    let url = try result.get()
                    try await file(url)
                } catch { report(error) }
            }
        }.onChange(of: photo) { _, next in if let next { Task { await choose(next) } } }
    }
    private func size(_ bytes: Int) -> String { ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file) }
    private func file(_ url: URL) async throws {
        guard !busy else { return }
        preparing = true; defer { preparing = false }
        let limit = limit
        let data = try await Task.detached(priority: .userInitiated) {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            let n = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize
            guard let n, n > 0, n <= limit else {
                throw OrbitFailure(site: "ios.alliance.media.import.size", message: "Choose a smaller image within the upload limit.", detail: "File has \(n ?? -1) bytes; allowed 1 through \(limit)")
            }
            return try Data(contentsOf: url, options: .mappedIfSafe)
        }.value
        await editor.upload(.init(id: UUID().uuidString.lowercased(), name: url.lastPathComponent, data: data), game: game)
    }
    private func choose(_ item: PhotosPickerItem) async {
        guard !busy else { return }
        preparing = true; defer { preparing = false; photo = nil }
        do {
            guard let data = try await item.loadTransferable(type: Data.self) else { throw OrbitFailure.invalid("ios.alliance.media.photo", "Photos did not return image bytes") }
            let ext = item.supportedContentTypes.first?.preferredFilenameExtension ?? "jpg"
            await editor.upload(.init(id: UUID().uuidString.lowercased(), name: "Alliance-\(UUID().uuidString.prefix(6)).\(ext)", data: data), game: game)
        } catch { report(error) }
    }
    private func report(_ error: Error) {
        guard !(error is CancellationError), (error as NSError).code != NSUserCancelledError else { return }
        game.report(error, operation: "Select alliance image")
    }
}
