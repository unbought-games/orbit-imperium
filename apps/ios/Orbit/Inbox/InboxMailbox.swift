import Foundation
import Combine

/// The page cursor, rows, names and unread count belong to the same server observation.
private struct InboxReportsPage {
    var rows: [JSONValue] = []
    var names: [String: String] = [:]
    var cursor: String?
    var unread: Int?
    var revision: String?
}

@MainActor
final class InboxMailbox: ObservableObject {
    @Published var folder = InboxFolder.inbox
    @Published var search = ""
    @Published var unreadOnly = false
    @Published var sort = InboxSort.newest
    @Published var reportKind = ""
    @Published var reportStatus = ""
    @Published var selection = Set<String>()
    @Published var editing = false
    @Published var limit = 50
    @Published private(set) var rows: [InboxItem] = []
    @Published private(set) var contacts: [JSONValue] = []
    @Published private(set) var names: [String: String] = [:]
    @Published private(set) var counts: [InboxFolder: Int] = [:]
    @Published private(set) var ready = false
    @Published private(set) var busy = false
    @Published private(set) var loading = false
    @Published private(set) var hasMoreReports = false
    @Published private(set) var reportsAvailable = true
    @Published private(set) var failure: OrbitFailure?
    @Published private(set) var remaining: [(InboxOperation, [InboxItem])] = []
    private var generation = 0
    private var pendingSocial: (action: JSONValue, revision: Int)?
    private var workBinding: PlayerBinding?
    private var selectionContext: [String] {
        [folder.rawValue, search, sort.rawValue, reportKind, reportStatus, String(unreadOnly)]
    }
    private var loadedReports = 50
    private var snapshot: [InboxItem] = []

    var shown: [InboxItem] { Array(rows.prefix(limit)) }
    var chosen: [InboxItem] { rows.filter { selection.contains($0.id) } }
    var filtered: Bool { !search.isEmpty || unreadOnly || (folder == .reports && (!reportStatus.isEmpty || !reportKind.isEmpty)) }
    var includesReports: Bool { reportsAvailable && [.inbox, .reports, .archived].contains(folder) }

    func refilter(reset: Bool = true) {
        if reset { selection = []; limit = 50 }
        let term = search.trimmingCharacters(in: .whitespacesAndNewlines)
        let matching = snapshot.filter { item in
            (folder == .inbox || folder == .archived || item.folder == folder) &&
            (!unreadOnly || item.unread) &&
            (term.isEmpty || [item.title, item.subtitle, item.label].contains { $0.localizedCaseInsensitiveContains(term) }) &&
            (folder != .reports || (reportKind.isEmpty || item.source.mailText("kind") == reportKind) &&
             (reportStatus != "starred" || item.starred) && (reportStatus != "unread" || item.unread))
        }
        rows = InboxItem.ordered(matching, sort: includesReports ? sort : .newest)
        selection.formIntersection(Set(rows.map(\.id)))
    }

    func cancelSelection() { selection = []; editing = false }

    func setFolder(_ next: InboxFolder) {
        guard next != folder else { return }
        generation += 1
        folder = next
        cancelSelection()
        limit = 50
        loadedReports = 50
        snapshot = []; rows = []; contacts = []; ready = false; hasMoreReports = false; failure = nil
    }

    func load(_ game: GameStore, complete: Bool = false, minimum: Int? = nil) async {
        guard !busy, let binding = game.player else { return }
        reportsAvailable = game.inboxReportsAvailable
        if folder == .reports && !reportsAvailable { setFolder(.inbox) }
        if !reportsAvailable { counts[.reports] = 0 }
        let folder = folder
        generation += 1
        let request = generation
        loading = true
        defer { if request == generation { loading = false } }
        do {
            if folder.contacts {
                let directory = try await Self.socialPages(game, type: "Contacts", folder: folder).flatMap { $0["contacts"].arrayValue }
                try Task.checkCancellation()
                guard request == generation, game.player == binding else { return }
                contacts = directory
            } else {
                let archived = folder == .archived
                let wantsDirect = [.inbox, .conversations, .archived].contains(folder)
                let wantsAlliance = [.inbox, .alliance, .archived].contains(folder)
                let fetchReports = includesReports, requested = complete ? Int.max : minimum ?? loadedReports
                let order = sort, kind = folder == .reports ? reportKind : ""
                let unread = unreadOnly || (folder == .reports && reportStatus == "unread")
                let starred = folder == .reports && reportStatus == "starred"
                async let direct = Self.readSource("Load direct messages") {
                    wantsDirect ? try await Self.socialPages(game, type: archived ? "ArchivedConversations" : "Conversations") : []
                }
                async let circular = Self.readSource("Load alliance messages") {
                    wantsAlliance ? try await Self.socialPages(game, type: archived ? "ArchivedCirculars" : "Circulars") : []
                }
                async let reportPage = Self.readSource("Load mission reports") {
                    fetchReports ? try await Self.reportPages(game, archived: archived, minimum: requested, sort: order,
                                                              kind: kind, unread: unread, starred: starred) : InboxReportsPage()
                }
                let (directPage, alliancePage, reportResult) = await (direct, circular, reportPage)
                try Task.checkCancellation()
                guard request == generation, game.player == binding else { return }
                var updated = snapshot
                if let pages = directPage.value {
                    let directRows = try Self.items(.conversation, pages.flatMap { $0["conversations"].arrayValue }, viewer: binding.player)
                    updated.removeAll { $0.kind == .conversation }; updated += directRows
                    if wantsDirect && !archived { counts[.conversations] = directRows.filter(\.unread).count }
                }
                if let pages = alliancePage.value {
                    let circularRows = try Self.items(.circular, pages.flatMap { $0["circulars"].arrayValue }, viewer: binding.player)
                    let notices = try Self.items(.application, pages.first?["application_notices"].arrayValue ?? [], viewer: binding.player)
                    updated.removeAll { $0.kind == .circular || $0.kind == .application }; updated += circularRows + notices
                    if wantsAlliance && !archived { counts[.alliance] = (circularRows + notices).filter(\.unread).count }
                }
                if let reports = reportResult.value {
                    let reportRows = try Self.items(.report, reports.rows, viewer: binding.player, names: reports.names)
                    updated.removeAll { $0.kind == .report }; updated += reportRows
                    names = reports.names
                    loadedReports = max(50, reports.rows.count)
                    hasMoreReports = fetchReports && reports.cursor != nil
                    if !archived, let count = reports.unread { counts[.reports] = count }
                }
                if let direct = counts[.conversations], let alliance = counts[.alliance], let reports = counts[.reports] {
                    counts[.inbox] = direct + alliance + reports
                }
                snapshot = updated
                if let problem = directPage.failure ?? alliancePage.failure ?? reportResult.failure {
                    refilter(reset: false)
                    failure = problem
                    return
                }
                refilter(reset: false)
            }
            ready = true
            failure = nil
        } catch {
            guard request == generation, !(error is CancellationError), !Task.isCancelled else { return }
            failure = .describe(error, operation: "Refresh \(folder.rawValue)")
        }
    }

    private static func readSource<T>(_ operation: String, _ read: () async throws -> T) async -> (value: T?, failure: OrbitFailure?) {
        do { return (try await read(), nil) }
        catch { return (nil, .describe(error, operation: operation)) }
    }

    func more(_ game: GameStore) async {
        limit += 50
        if hasMoreReports && rows.count < limit { await load(game, minimum: loadedReports + 50) }
    }

    func selectAll(_ game: GameStore) async {
        if !hasMoreReports, selection == Set(rows.map(\.id)) { selection = []; return }
        let context = selectionContext
        if hasMoreReports { await load(game, complete: true) }
        guard context == selectionContext, ready, failure == nil, !hasMoreReports else { return }
        selection = Set(rows.map(\.id))
    }

    /// Archive all always operates on the entire live inbox, independently of folder or filters.
    static func eligibleForArchive(_ game: GameStore) async throws -> [InboxItem] {
        guard let binding = game.player else { throw CancellationError() }
        async let conversations = socialPages(game, type: "Conversations")
        async let circulars = socialPages(game, type: "Circulars")
        let reports = game.inboxReportsAvailable ? try await reportPages(game, archived: false, minimum: .max, sort: .newest, kind: "", unread: false, starred: false) : InboxReportsPage()
        let (d, c) = try await (conversations, circulars)
        guard game.player == binding else { throw CancellationError() }
        return try (items(.conversation, d.flatMap { $0["conversations"].arrayValue }, viewer: binding.player) +
                    items(.circular, c.flatMap { $0["circulars"].arrayValue }, viewer: binding.player) +
                    items(.report, reports.rows, viewer: binding.player)).filter(\.archivable)
    }

    static func items(_ kind: InboxKind, _ values: [JSONValue], viewer: String,
                      names: [String: String] = [:]) throws -> [InboxItem] {
        var seen = Set<String>()
        return try values.compactMap {
            guard let item = InboxItem(kind, $0, viewer: viewer, names: names) else {
                throw OrbitFailure.invalid("ios.inbox.row", "Missing \(kind.rawValue) identity in mailbox page")
            }
            return seen.insert(item.sourceID).inserted ? item : nil
        }
    }

    private static func socialPages(_ game: GameStore, type: String, folder: InboxFolder? = nil) async throws -> [JSONValue] {
        var pages: [JSONValue] = [], seen = Set<String>()
        var cursor: String?
        repeat {
            try Task.checkCancellation()
            var query: [String: JSONValue] = ["type": .string(type), "limit": 50, "cursor": cursor.map(JSONValue.string) ?? .null]
            if let folder { query["kind"] = .string(folder == .blocks ? "Blocks" : folder.rawValue) }
            if type == "Circulars", cursor == nil { query["include_application_notices"] = true }
            let page = try await game.socialQuery(.object(query))
            let field = folder != nil ? "contacts" : type.hasSuffix("Circulars") ? "circulars" : "conversations"
            guard case .array = page[field] else { throw OrbitFailure.invalid("ios.inbox.social.page", "Missing \(field) array for \(type)") }
            pages.append(page)
            cursor = page["next_cursor"].stringValue
            if let cursor, !seen.insert(cursor).inserted { throw OrbitFailure.invalid("ios.inbox.social.cursor", "Repeated \(type) cursor") }
        } while cursor != nil
        return pages
    }

    private static func reportPages(_ game: GameStore, archived: Bool, minimum: Int, sort: InboxSort, kind: String,
                                    unread: Bool, starred: Bool) async throws -> InboxReportsPage {
        var result = InboxReportsPage(), seen = Set<String>()
        repeat {
            try Task.checkCancellation()
            let filter: JSONValue = ["hidden": .bool(archived), "unread_only": .bool(unread),
                                     "starred_only": .bool(starred), "sort": .string(sort.rawValue)]
            let response = try await game.read("reports", fields: [
                "cursor": result.cursor.map(JSONValue.string) ?? .null, "kind": kind.isEmpty ? .null : .string(kind),
                "filter": filter, "limit": 50, "include_hidden": .bool(archived)
            ], headers: ["X-Orbit-Report-Preview": "1"])
            let data = response["data"]
            guard let revision = response["viewer_revision"].stringValue, case let .array(items) = data["items"],
                  let more = data["has_more"].boolValue else { throw OrbitFailure.invalid("ios.inbox.report.page", "Missing report page or revision") }
            if let old = result.revision, old != revision {
                result = InboxReportsPage(); seen.removeAll(); continue
            }
            result.revision = revision
            result.rows += items
            result.names.merge(data["player_names"].objectValue.compactMapValues(\.stringValue)) { _, new in new }
            result.unread = data["unread_count"].intValue ?? result.unread
            result.cursor = more ? data["next_cursor"].stringValue : nil
            if more && (result.cursor == nil || !seen.insert(result.cursor!).inserted) {
                throw OrbitFailure.invalid("ios.inbox.report.cursor", "Missing or repeated continuation on unfinished report page")
            }
            if !more || result.rows.count >= minimum { return result }
        } while true
    }

    func run(_ operation: InboxOperation, _ items: [InboxItem], game: GameStore) async {
        guard !busy, !game.isSubmitting, !game.pendingCommand else { return }
        workBinding = game.player
        pendingSocial = nil
        let eligible = items.filter { operation == .read ? $0.unread : $0.archivable }
        let reports = eligible.filter { $0.kind == .report }
        let batch = operation == .read ? 1000 : 250
        remaining = stride(from: 0, to: reports.count, by: batch).map {
            (operation, Array(reports[$0..<min($0 + batch, reports.count)]))
        } + eligible.filter { $0.kind != .report }.map { (operation, [$0]) }
        await resume(game)
    }

    func resume(_ game: GameStore) async {
        guard !busy, !remaining.isEmpty, !game.isSubmitting, !game.pendingCommand, let player = game.player else { return }
        guard workBinding == player else {
            remaining = []; pendingSocial = nil
            return
        }
        if let pending = pendingSocial, game.communityRevision > pending.revision && game.lastCommunityAction == pending.action {
            remaining.removeFirst()
        }
        pendingSocial = nil
        busy = true
        generation += 1
        loading = false
        var issue: OrbitFailure?
        do {
            while let (op, items) = remaining.first, let first = items.first {
                guard game.player == player else { throw CancellationError() }
                if first.kind == .report {
                    let ids = JSONValue.array(items.map { .string($0.sourceID) })
                    if op == .read {
                        _ = try await game.read("reports/read", fields: ["reports": ids])
                    } else {
                        _ = try await game.submit(command: ["type": "World", "action": ["type": "SetReportsHidden", "reports": ids, "hidden": .bool(op == .archive)]])
                    }
                } else if let action = first.socialAction(op) {
                    let revision = game.communityRevision
                    do { _ = try await game.socialCommand(action) }
                    catch {
                        if game.saved?.payload["action"] == action { pendingSocial = (action, revision) }
                        throw error
                    }
                }
                remaining.removeFirst()
            }
        } catch { issue = .describe(error, operation: "Update selected inbox items") }
        busy = false
        await load(game)
        if let issue { failure = issue }
        else { cancelSelection() }
        await game.refreshInboxBadge()
    }

    func star(_ item: InboxItem, game: GameStore) async {
        guard !busy else { return }
        busy = true
        do {
            _ = try await game.submit(command: ["type": "World", "action": ["type": "SetReportStarred", "report": .string(item.sourceID), "starred": .bool(!item.starred)]])
            busy = false
            await load(game)
        } catch {
            busy = false
            failure = .describe(error, operation: "Change report star")
        }
    }
}

extension GameStore {
    var inboxReportsAvailable: Bool {
        !selectedBodyID.isEmpty && overview["capabilities"].arrayValue.contains { $0["capability"] == "Transport" && $0["enabled"] == true }
    }
}
