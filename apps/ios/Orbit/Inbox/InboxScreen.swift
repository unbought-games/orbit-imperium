import SwiftUI

struct InboxScreen: View {
    @EnvironmentObject private var game: GameStore
    @StateObject private var model = InboxMailbox()
    @StateObject private var drafts = InboxDrafts()
    @Environment(\.scenePhase) private var scene
    @ScaledMetric(relativeTo: .body) private var searchHeight: CGFloat = 44
    @State private var archiveReview = false
    @State private var composing = false
    @State private var galaxyTarget: InboxGalaxyTarget?
    @State private var confirmation: InboxConfirmation?

    private var blocked: Bool { model.busy || !model.remaining.isEmpty || game.pendingCommand || game.isSubmitting }
    private var refreshKey: String {
        [game.player?.epoch ?? "", game.player?.player ?? "", game.revision, String(game.communityRevision),
         model.folder.rawValue, model.sort.rawValue, model.reportKind, model.reportStatus, String(model.unreadOnly),
         scene == .active ? "active" : "inactive"].joined(separator: "|")
    }

    var body: some View {
        List {
            if model.folder.contacts {
                if !model.contacts.isEmpty {
                    ForEach(model.contacts, id: \.mailPlayerID) { contact in
                        InboxContactRow(contact: contact, drafts: drafts) { Task { await model.load(game) } }
                    }
                }
            } else {
                controls
                if model.editing { selectionBar }
                if !model.rows.isEmpty {
                    ForEach(model.shown) { item in mailRow(item) }
                }
                if model.shown.count < model.rows.count || model.hasMoreReports {
                    let searchingPages = model.hasMoreReports && !model.search.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                    VStack(alignment: .leading, spacing: 2) {
                        if searchingPages {
                            Text("Search includes loaded reports.").font(.footnote).foregroundStyle(OrbitPalette.muted)
                        }
                        Button(searchingPages ? "Search remaining reports" : "Load more") {
                            Task {
                                if searchingPages { await model.load(game, complete: true) }
                                else { await model.more(game) }
                            }
                        }.disabled(model.loading)
                    }.listRowBackground(OrbitPalette.background)
                }
            }
            if let failure = model.failure {
                InboxProblem(failure: failure, retryTitle: model.remaining.isEmpty ? "Retry" : "Retry remaining items") {
                    Task {
                        if model.remaining.isEmpty { await model.load(game) }
                        else { await model.resume(game) }
                    }
                }
            }
            if !model.remaining.isEmpty && model.failure == nil && !model.busy {
                Button("Retry remaining items") { Task { await model.resume(game) } }.disabled(game.pendingCommand || game.isSubmitting)
            }
            if model.loading && !model.ready {
                ProgressView("Loading \(model.folder.rawValue.lowercased())")
            } else if model.busy {
                ProgressView("Updating inbox")
            } else if model.ready && model.failure == nil && (model.folder.contacts ? model.contacts.isEmpty : model.rows.isEmpty) {
                empty
            }
        }
        .listStyle(.plain).scrollContentBackground(.hidden).background(OrbitPalette.background)
        .environment(\.defaultMinListRowHeight, 44)
        .navigationTitle("Inbox")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button { composing = true } label: { Label("Compose", systemImage: "square.and.pencil") }
                if !model.folder.contacts {
                    Menu {
                        Button(model.editing ? "Done selecting" : "Select messages", systemImage: "checklist") {
                            if model.editing { model.cancelSelection() } else { model.editing = true }
                        }.disabled(blocked)
                        if !model.editing {
                            Button("Mark shown as read", systemImage: "envelope.open") {
                                Task { await model.run(.read, model.shown, game: game) }
                            }.disabled(blocked || !model.shown.contains(where: \.unread))
                        }
                        if model.folder != .archived {
                            Button("Archive all…", systemImage: "archivebox") { archiveReview = true }.disabled(blocked)
                        }
                    } label: { Label("Inbox actions", systemImage: "ellipsis.circle") }
                }
            }
        }
        .safeAreaInset(edge: .top, spacing: 0) {
            if model.folder.contacts { folderControls.padding(.horizontal, 16).background(OrbitPalette.background) }
        }
        .gamePageHeader()
        .refreshable { await model.load(game) }
        .task(id: refreshKey) {
            guard scene == .active else { return }
            await model.load(game)
            while !Task.isCancelled {
                do { try await Task.sleep(for: .seconds(120)) } catch { return }
                await model.load(game)
            }
        }
        .onChange(of: game.communityRevision) { _, _ in
            if let action = game.lastCommunityAction { drafts.confirmed(action) }
        }
        .onChange(of: model.search) { _, _ in model.refilter() }
        .onChange(of: model.unreadOnly) { _, _ in model.refilter() }
        .onChange(of: model.sort) { _, _ in model.refilter() }
        .onChange(of: model.reportKind) { _, _ in model.refilter() }
        .onChange(of: model.reportStatus) { _, _ in model.refilter() }
        .navigationDestination(isPresented: $composing) {
            InboxRecipientScreen(drafts: drafts) {
                model.setFolder(.alliance)
                composing = false
            }
        }
        .navigationDestination(item: $galaxyTarget) { target in
            GalaxyScreen(coordinates: target.address.json, kind: target.kind)
        }
        .navigationDestination(isPresented: $archiveReview) {
            InboxArchiveScreen { items in
                archiveReview = false
                Task { await model.run(.archive, items, game: game) }
            }
        }
        .confirmationDialog(confirmation?.title ?? "", isPresented: Binding(get: { confirmation != nil }, set: { if !$0 { confirmation = nil } }),
                            titleVisibility: .visible, presenting: confirmation) { value in
            Button(value.action) { Task { await model.run(value.operation, value.items, game: game) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var folderControls: some View {
        HStack {
            Menu {
                Section("Mailboxes") {
                    ForEach(InboxFolder.allCases.filter { !$0.contacts && ($0 != .reports || model.reportsAvailable) }) { folder in folderButton(folder) }
                }
                Section("Contacts") {
                    ForEach(InboxFolder.allCases.filter(\.contacts)) { folder in folderButton(folder) }
                }
            } label: {
                HStack(spacing: 7) {
                    Image(systemName: model.folder.symbol)
                    Text(model.folder.rawValue).fontWeight(.semibold)
                    Image(systemName: "chevron.down").font(.caption2.bold())
                }.frame(minHeight: 44)
            }.accessibilityLabel("Mailboxes, \(model.folder.rawValue)").disabled(model.busy)
            Spacer()
            if !model.folder.contacts {
                Button {
                    model.unreadOnly.toggle()
                } label: {
                    Label("Unread", systemImage: model.unreadOnly ? "line.3.horizontal.decrease.circle.fill" : "line.3.horizontal.decrease.circle")
                        .font(.subheadline).frame(minHeight: 44)
                }.accessibilityAddTraits(model.unreadOnly ? .isSelected : [])
                if model.includesReports { filterMenu }
            }
        }
    }

    @ViewBuilder private func folderButton(_ folder: InboxFolder) -> some View {
        let count = model.counts[folder] ?? 0
        Button {
            model.setFolder(folder)
        } label: {
            Label(folder.rawValue + (count > 0 ? " (\(count >= 99 ? "99+" : String(count)) unread)" : ""),
                  systemImage: model.folder == folder ? "checkmark" : folder.symbol)
        }
    }

    private var controls: some View {
        VStack(alignment: .leading, spacing: 6) {
            folderControls
            HStack(spacing: 0) {
                InboxSearchField(text: $model.search)
                    .frame(maxWidth: .infinity)
                    .frame(height: max(44, searchHeight))
                if !model.search.isEmpty {
                    Button { model.search = "" } label: {
                        Image(systemName: "xmark.circle.fill").frame(minWidth: 44, minHeight: 44)
                    }.accessibilityLabel("Clear search")
                }
            }
            .background(OrbitPalette.panel, in: RoundedRectangle(cornerRadius: 10))
            if model.folder == .reports && (!model.reportKind.isEmpty || !model.reportStatus.isEmpty) {
                Button("Clear filters · \([InboxReportPreview.kindLabel(model.reportKind), model.reportStatus.capitalized].filter { !$0.isEmpty }.joined(separator: ", "))") {
                    model.reportStatus = ""; model.reportKind = ""
                }.font(.footnote)
            }
        }
        .buttonStyle(.borderless).listRowBackground(OrbitPalette.background)
        .listRowInsets(.init(top: 0, leading: 16, bottom: 12, trailing: 16))
    }

    private var filterMenu: some View {
        Menu {
            Picker("Sort by", selection: $model.sort) {
                ForEach(InboxSort.allCases, id: \.self) { Text($0.label).tag($0) }
            }.pickerStyle(.menu)
            if model.folder == .reports {
                Picker("Report type", selection: $model.reportKind) {
                    Text("All types").tag("")
                    ForEach(InboxReportPreview.kinds, id: \.self) { Text(InboxReportPreview.kindLabel($0)).tag($0) }
                }
                Picker("Report status", selection: $model.reportStatus) {
                    Text("All reports").tag(""); Text("Starred").tag("starred"); Text("Unread").tag("unread")
                }
            }
        } label: { Image(systemName: "slider.horizontal.3").frame(width: 44, height: 44) }
        .accessibilityLabel("Sort and filter")
    }

    private var selectionBar: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack {
                Text("\(model.chosen.count) selected").font(.subheadline.bold())
                Spacer()
                Button {
                    Task { await model.selectAll(game) }
                } label: {
                    Text(!model.rows.isEmpty && !model.hasMoreReports && model.chosen.count == model.rows.count ? "Clear selection" : "Select all")
                        .frame(minWidth: 44, minHeight: 44)
                }.disabled(model.loading || blocked)
                Button { model.cancelSelection() } label: { Text("Done").frame(minWidth: 44, minHeight: 44) }
            }
            HStack(spacing: 18) {
                Button { Task { await model.run(.read, model.chosen, game: game) } } label: { Text("Mark as read").frame(minHeight: 44) }
                    .disabled(blocked || !model.chosen.contains(where: \.unread))
                Button { review(model.chosen) } label: { Text(model.folder == .archived ? "Move to inbox" : "Archive").frame(minHeight: 44) }
                    .disabled(blocked || !model.chosen.contains(where: \.archivable))
            }
        }.buttonStyle(.borderless).font(.subheadline).listRowBackground(OrbitPalette.panel)
        .listRowInsets(EdgeInsets(top: 0, leading: 16, bottom: 0, trailing: 16))
    }

    @ViewBuilder private func mailRow(_ item: InboxItem) -> some View {
        Group {
            if model.editing {
                Button {
                    if !model.selection.insert(item.id).inserted { model.selection.remove(item.id) }
                } label: {
                    HStack(spacing: 12) {
                        Image(systemName: model.selection.contains(item.id) ? "checkmark.circle.fill" : "circle")
                            .foregroundStyle(OrbitPalette.ice)
                        content(item)
                    }
                }.disabled(blocked).accessibilityAddTraits(model.selection.contains(item.id) ? .isSelected : [])
            } else {
                NavigationLink { destination(item) } label: { content(item) }
                    .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                        if item.archivable { Button(model.folder == .archived ? "Move to inbox" : "Archive") { review([item]) }.tint(.indigo) }
                        if item.kind == .report {
                            Button(item.starred ? "Unstar" : "Star") { Task { await model.star(item, game: game) } }.tint(.orange)
                        }
                        if item.unread { Button("Read") { Task { await model.run(.read, [item], game: game) } }.tint(.blue) }
                    }
                    .contextMenu {
                        if [.reports, .archived].contains(model.folder), let target = InboxGalaxyTarget(item.source) {
                            Button("Open \(target.address.display) in Galaxy", systemImage: "sparkles") { galaxyTarget = target }
                        }
                        if item.unread { Button("Mark as read", systemImage: "envelope.open") { Task { await model.run(.read, [item], game: game) } } }
                        if item.kind == .report {
                            Button(item.starred ? "Remove star" : "Star report", systemImage: "star") { Task { await model.star(item, game: game) } }
                        }
                        if item.archivable { Button(model.folder == .archived ? "Move to inbox" : "Archive", systemImage: "archivebox") { review([item]) } }
                    }.disabled(model.busy)
            }
        }.listRowBackground(OrbitPalette.background)
    }

    private func content(_ item: InboxItem) -> some View {
        HStack(alignment: .top, spacing: 10) {
            if !model.editing {
                Image(systemName: item.kind == .application ? "person.badge.plus" : item.folder.symbol)
                    .font(.subheadline).foregroundStyle(item.unread ? OrbitPalette.ice : OrbitPalette.muted)
                    .frame(width: 32, height: 32).background(OrbitPalette.panel, in: Circle()).accessibilityHidden(true)
            }
            VStack(alignment: .leading, spacing: 4) {
                HStack(alignment: .firstTextBaseline) {
                    Text(item.label).lineLimit(1)
                    if item.starred { Image(systemName: "star.fill").foregroundStyle(OrbitPalette.gold).accessibilityLabel("Starred") }
                    Spacer(minLength: 3)
                    Text(item.date.formatted(date: Calendar.current.isDateInToday(item.date) ? .omitted : .abbreviated,
                                             time: Calendar.current.isDateInToday(item.date) ? .shortened : .omitted))
                        .accessibilityLabel(item.date.formatted())
                    if item.unread { Circle().fill(OrbitPalette.ice).frame(width: 7, height: 7).accessibilityLabel("Unread") }
                }.font(.caption).foregroundStyle(OrbitPalette.muted)
                if item.kind == .report {
                    InboxReportSummary(header: item.source, names: model.names, viewer: game.player?.player ?? "")
                    if [.reports, .archived].contains(model.folder), item.hasOutboundFleet(in: game.overview, now: game.serverNow) {
                        Label("Fleet en route", systemImage: "paperplane").font(.caption).foregroundStyle(OrbitPalette.ice)
                    }
                } else {
                    Text(item.title).fontWeight(item.unread ? .semibold : .regular).foregroundStyle(.primary)
                    Text(verbatim: item.subtitle).font(.subheadline).foregroundStyle(OrbitPalette.muted).lineLimit(2)
                }
            }
        }.padding(.vertical, 4).contentShape(Rectangle())
    }

    @ViewBuilder private func destination(_ item: InboxItem) -> some View {
        switch item.kind {
        case .conversation: InboxConversationScreen(playerID: item.sourceID, drafts: drafts)
        case .circular: InboxCircularReader(item: item, drafts: drafts)
        case .application: AllianceScreen(applicationID: item.sourceID)
        case .report: InboxReportView(reportID: item.sourceID) { Task { await model.load(game) } }
        }
    }

    private func review(_ items: [InboxItem]) {
        let targets = items.filter(\.archivable)
        guard !targets.isEmpty else { return }
        confirmation = InboxConfirmation(operation: model.folder == .archived ? .restore : .archive, items: targets)
    }

    private var empty: some View {
        let filtered = !model.folder.contacts && model.filtered
        let title: String = if filtered { model.hasMoreReports ? "No matches in loaded mail" : "No matching messages" } else {
            switch model.folder {
            case .inbox: "Your inbox is empty"
            case .archived: "Your archive is empty"
            case .friends: "No friends yet"
            case .requests: "No friend requests"
            case .blocks: "No blocked players"
            case .conversations: "No direct messages yet"
            case .reports: "No mission reports yet"
            case .alliance: "No alliance messages yet"
            }
        }
        return ContentUnavailableView {
            Label(title, systemImage: model.folder.symbol)
        } actions: {
            if filtered { Button("Clear filters") { model.search = ""; model.unreadOnly = false; model.reportStatus = ""; model.reportKind = "" } }
            else if [.inbox, .friends, .conversations].contains(model.folder) { Button("Compose a message") { composing = true } }
        }.listRowBackground(OrbitPalette.background).listRowSeparator(.hidden)
    }
}

private struct InboxConfirmation {
    let operation: InboxOperation
    let items: [InboxItem]
    var action: String { operation == .archive ? "Archive" : "Move to inbox" }
    var title: String { "\(action) \(items.count == 1 ? items[0].title : "\(items.count) items")?" }
}

/// The editable control fills the entire painted search surface, including the icon and vertical insets.
private struct InboxSearchField: UIViewRepresentable {
    @Binding var text: String

    func makeCoordinator() -> Coordinator { Coordinator(text: $text) }

    func makeUIView(context: Context) -> UITextField {
        let field = UITextField()
        field.placeholder = "Search inbox"
        field.accessibilityLabel = "Search inbox"
        field.font = .preferredFont(forTextStyle: .body)
        field.adjustsFontForContentSizeCategory = true
        field.autocapitalizationType = .none
        field.returnKeyType = .search
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        let icon = UIImageView(image: UIImage(systemName: "magnifyingglass"))
        icon.contentMode = .center
        icon.tintColor = UIColor(OrbitPalette.muted)
        icon.frame = CGRect(x: 0, y: 0, width: 40, height: 44)
        icon.isAccessibilityElement = false
        field.leftView = icon
        field.leftViewMode = .always
        field.addTarget(context.coordinator, action: #selector(Coordinator.edited(_:)), for: .editingChanged)
        field.addTarget(context.coordinator, action: #selector(Coordinator.submitted(_:)), for: .editingDidEndOnExit)
        return field
    }

    func updateUIView(_ field: UITextField, context: Context) {
        context.coordinator.text = $text
        if field.text != text { field.text = text }
    }

    final class Coordinator: NSObject {
        var text: Binding<String>
        init(text: Binding<String>) { self.text = text }
        @objc func edited(_ field: UITextField) { text.wrappedValue = field.text ?? "" }
        @objc func submitted(_ field: UITextField) { field.resignFirstResponder() }
    }
}
