import SwiftUI

struct AllianceSearch: Equatable {
    var search = ""
    var recruiting = false
    var language = ""
    var beginners = ""
    var activity = ""
    var offset = 0
    var hasFilters: Bool { recruiting || !language.isEmpty || !beginners.isEmpty || !activity.isEmpty }
    var query: JSONValue {
        func optional(_ value: String) -> JSONValue { value.isEmpty ? .null : .string(value) }
        return ["type": "Directory", "search": .string(search), "recruiting_only": .bool(recruiting),
                "offset": .int(Int64(offset)), "language": optional(language), "beginners": optional(beginners),
                "activity": optional(activity)]
    }
    static let languages = ["en":"English", "es":"Español", "fr":"Français", "de":"Deutsch", "pt":"Português",
                            "it":"Italiano", "nl":"Nederlands", "pl":"Polski", "uk":"Українська", "ru":"Русский",
                            "tr":"Türkçe", "ar":"العربية", "hi":"हिन्दी", "zh":"中文", "ja":"日本語", "ko":"한국어"]
    static let experiences = ["Welcome":"Beginners welcome", "Experienced":"Experienced players preferred"]
    static let activities = ["Flexible":"Play whenever you like", "Weekly":"Play at least weekly", "Daily":"Daily play expected"]
    static func preferences(_ summary: JSONValue) -> String {
        let profile = summary["recruitment_profile"]
        let languages = profile["languages"].arrayValue.compactMap { $0.stringValue }.map { Self.languages[$0] ?? $0 }
        return (languages + [experiences[profile.allianceText("beginners")], activities[profile.allianceText("activity")]].compactMap { $0 }).joined(separator: " · ")
    }
    static func mode(_ summary: JSONValue) -> String {
        switch summary["recruitment"] {
        case "Open": "Open to join"
        case "Application": "Accepting applications"
        default: "Recruitment closed"
        }
    }
}

struct AllianceDirectory: View {
    @ObservedObject var model: AllianceWorkspaceModel
    @EnvironmentObject private var game: GameStore
    @State private var search = AllianceSearch()
    @State private var draft = ""
    @State private var filters = false
    @State private var result: JSONValue?
    @State private var failed = false
    @State private var loading = true
    @State private var version = 0

    var body: some View {
        List {
            NavigationLink { UniverseWars(model: model) } label: { Label("Universe wars", systemImage: "flag") }
                .listRowBackground(OrbitPalette.panel)
            Section {
                HStack {
                    Image(systemName: "magnifyingglass").foregroundStyle(OrbitPalette.muted)
                    TextField("Search by name or tag", text: $draft).submitLabel(.search)
                        .autocorrectionDisabled().onSubmit { submitSearch() }
                    Button("Search") { submitSearch() }.buttonStyle(.borderless)
                }
                Button { filters = true } label: {
                    HStack {
                        Label("Filters", systemImage: "slider.horizontal.3")
                        Spacer()
                        if search.hasFilters { Text("Applied").font(.footnote).foregroundStyle(OrbitPalette.muted) }
                    }.frame(minHeight: 32)
                }
            }.listRowBackground(OrbitPalette.panel)
            if failed {
                Button("Retry directory") { version += 1 }.listRowBackground(OrbitPalette.panel)
            } else if let result {
                let count = result["directory_count"].intValue ?? 0
                Section(count == 1 ? "1 alliance" : "\(count) alliances") {
                    if result["directory"].arrayValue.isEmpty {
                        VStack(alignment: .leading, spacing: 6) {
                            Text(search.hasFilters || !search.search.isEmpty ? "No alliances match your search." : "No alliances yet.")
                            if search.hasFilters || !search.search.isEmpty {
                                Button("Clear search and filters") { draft = ""; search = .init() }.buttonStyle(.borderless)
                            }
                        }
                    }
                    ForEach(result["directory"].arrayValue, id: \.allianceRowID) { summary in
                        NavigationLink {
                            AlliancePublicPage(model: model, allianceID: summary.allianceRowID)
                        } label: {
                            HStack(spacing: 12) {
                                AllianceCrest(summary: summary, size: 42)
                                VStack(alignment: .leading, spacing: 4) {
                                    Text("[\(summary.allianceText("tag"))] \(summary.allianceText("name"))").font(.headline)
                                    let members = summary["member_count"].intValue ?? 0
                                    Text("\(members) \(members == 1 ? "member" : "members") · \(AllianceSearch.mode(summary))")
                                        .font(.subheadline).foregroundStyle(OrbitPalette.muted)
                                    let preferences = AllianceSearch.preferences(summary)
                                    if !preferences.isEmpty { Text(preferences).font(.footnote).foregroundStyle(OrbitPalette.muted) }
                                }
                            }.padding(.vertical, 4)
                        }
                    }
                }.listRowBackground(OrbitPalette.panel).disabled(loading)
                if count > 20 || search.offset > 0 {
                    HStack {
                        Button("Previous") { search.offset = max(0, search.offset - 20) }.disabled(search.offset == 0)
                        Spacer()
                        Text("\(search.offset + 1)–\(min(search.offset + 20, count)) of \(count)").font(.caption)
                        Spacer()
                        Button("Next") { search.offset += 20 }.disabled(search.offset + 20 >= count)
                    }.disabled(loading).buttonStyle(.borderless).listRowBackground(OrbitPalette.panel)
                }
            }
            if loading { ProgressView("Loading alliances").listRowBackground(Color.clear) }
        }
        .allianceList("Discover alliances")
        .toolbar {
            NavigationLink { AllianceInvitationEntry(model: model) } label: { Label("Open alliance link", systemImage: "link") }
        }
        .task(id: search) { await load() }
        .onChange(of: version) { _, _ in Task { await load() } }
        .sheet(isPresented: $filters) {
            AllianceFilters(draft: search) { value in search = value; filters = false }
                .presentationDetents([.medium, .large]).presentationDragIndicator(.visible)
        }
    }

    private func submitSearch() {
        search.search = String(draft.trimmingCharacters(in: .whitespacesAndNewlines).prefix(48))
        search.offset = 0
    }
    private func load() async {
        let requested = search
        loading = true
        failed = false
        do {
            let response = try await AllianceAPI.query(requested.query, game: game)
            guard !Task.isCancelled, search == requested else { return }
            result = response
        } catch {
            guard !Task.isCancelled, search == requested else { return }
            failed = true
            game.report(error, operation: "Search alliance directory")
        }
        loading = false
    }
}

private struct AllianceFilters: View {
    @State var draft: AllianceSearch
    let apply: (AllianceSearch) -> Void
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Toggle("Only show recruiting", isOn: $draft.recruiting)
                    picker("Language", "Any language", AllianceSearch.languages, $draft.language)
                    picker("New players", "Any experience", AllianceSearch.experiences, $draft.beginners)
                    picker("Activity", "Any activity", AllianceSearch.activities, $draft.activity)
                }.listRowBackground(OrbitPalette.panel)
                Button("Reset filters") {
                    let search = draft.search
                    draft = AllianceSearch(search: search)
                }.disabled(!draft.hasFilters).listRowBackground(OrbitPalette.panel)
            }.allianceList("Alliance filters")
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                    ToolbarItem(placement: .confirmationAction) { Button("Apply") { draft.offset = 0; apply(draft) } }
                }
        }
    }
    private func picker(_ label: String, _ any: String, _ options: [String: String], _ binding: Binding<String>) -> some View {
        Picker(label, selection: binding) {
            Text(any).tag("")
            ForEach(options.keys.sorted(), id: \.self) { Text(options[$0] ?? $0).tag($0) }
        }
    }
}
