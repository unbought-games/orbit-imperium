import Foundation
import Combine

extension JSONValue {
    func allianceText(_ key: String, fallback: String = "") -> String {
        guard let text = self[key].stringValue, !text.isEmpty else { return fallback }
        return text
    }
    var allianceRowID: String { allianceText("id") }
    var alliancePlayerID: String { allianceText("player") }
}

enum AllianceAPI {
    @MainActor static func query(_ query: JSONValue, game: GameStore) async throws -> JSONValue {
        let view = try await game.allianceQuery(query)
        guard case .array = view["applications"], case .array = view["directory"],
              view.objectValue["alliance"] != nil else {
            throw OrbitFailure.invalid("ios.alliance.view", "Alliance query lacked membership, directory or applications")
        }
        return view
    }

    @MainActor static func publicPage(id: String?, invitation: String?, game: GameStore) async throws -> JSONValue {
        guard let player = game.player, id != nil || invitation != nil,
              id.map({ UUID(uuidString: $0) != nil }) ?? true,
              invitation.map({ UUID(uuidString: $0) != nil }) ?? true else {
            throw OrbitFailure.invalid("ios.alliance.link", "Invalid alliance or invitation identifier")
        }
        let leaf = invitation.map { "invitations/\($0)" } ?? "alliances/\(id ?? "")"
        let value = try await game.http.request("\(player.base)/\(leaf)", headers: GameStore.allianceHeaders)
        guard game.player == player else { throw CancellationError() }
        guard let returned = value["summary"]["id"].stringValue, UUID(uuidString: returned) != nil,
              id == nil || returned == id, value["summary"]["universe"].stringValue == player.universe else {
            throw OrbitFailure(site: "ios.alliance.public.identity", message: "This link points to a different alliance. Ask for a new invitation.",
                               detail: "Recruitment response did not match the requested alliance and universe.")
        }
        return value
    }
}

enum AllianceRules {
    enum Recruitment: Equatable { case alreadyMember, otherMember, pending, closed, join, limit, apply }
    static func recruitment(summary: JSONValue, detail: JSONValue, applications: [JSONValue]) -> Recruitment {
        if detail != .null { return detail["summary"]["id"] == summary["id"] ? .alreadyMember : .otherMember }
        if applications.contains(where: { $0["alliance"] == summary["id"] }) { return .pending }
        switch summary["recruitment"] {
        case "Open": return .join
        case "Application": return applications.count < 5 ? .apply : .limit
        default: return .closed
        }
    }

    static func validIdentity(name: String, tag: String) -> Bool {
        (3...48).contains(name.trimmingCharacters(in: .whitespacesAndNewlines).unicodeScalars.count)
        && tag.range(of: #"^[A-Za-z0-9]{3,8}$"#, options: .regularExpression) != nil
    }

    static func role(of member: JSONValue, detail: JSONValue) -> String {
        if detail["leader"] == member["player"] { return "Leader" }
        let roles = detail["roles"].arrayValue
        let named = roles.filter { $0["is_default"] != true && member["roles"].arrayValue.contains($0["id"]) }
        return named.isEmpty ? roles.first(where: { $0["is_default"] == true })?.allianceText("name") ?? "Member"
            : named.map { $0.allianceText("name") }.joined(separator: " · ")
    }

    static func appendOlder(current: JSONValue, page: JSONValue) -> JSONValue {
        guard current["summary"]["id"] == page["summary"]["id"], current["revision"] == page["revision"] else { return page }
        var result = page.objectValue
        var seen = Set<String>()
        result["posts"] = .array((current["posts"].arrayValue + page["posts"].arrayValue).filter { seen.insert($0.allianceRowID).inserted })
        return .object(result)
    }
}

@MainActor
final class AllianceWorkspaceModel: ObservableObject {
    @Published private(set) var detail: JSONValue = .null
    @Published private(set) var applications: [JSONValue] = []
    @Published private(set) var loaded = false
    @Published private(set) var loading = false
    @Published private(set) var sending = false
    @Published private(set) var notice = ""
    @Published private(set) var needsRefresh = false
    var busy: Bool { sending || loading || needsRefresh }
    var drafts: [String: String] = [:]
    private var generation = 0
    private var bound: PlayerBinding?

    func confirmed(_ action: JSONValue?) {
        guard let action else { return }
        switch action["type"] {
        case "Apply":
            let key = "apply-" + action.allianceText("alliance")
            if drafts[key] == action["text"].stringValue { drafts.removeValue(forKey: key) }
        case "CreatePost", "EditPost":
            let key = "notice-" + action.allianceText("alliance") + "-" + action.allianceText("post", fallback: "new")
            let title = drafts[key + "-title"]?.trimmingCharacters(in: .whitespacesAndNewlines)
            let body = drafts[key + "-body"]
            if (title == nil || title == action["title"].stringValue) && (body == nil || body == action["body"].stringValue) {
                for suffix in ["-title", "-body", "-revision"] { drafts.removeValue(forKey: key + suffix) }
            }
        default: break
        }
    }

    func can(_ permission: String) -> Bool { detail["permissions"].arrayValue.contains(.string(permission)) }

    func refresh(game: GameStore) async {
        guard !sending, let player = game.player else { return }
        generation += 1
        let read = generation
        loading = true
        defer { if generation == read { loading = false } }
        do {
            if bound != player {
                loaded = false
                detail = .null
                applications = []
                drafts.removeAll()
                bound = player
            }
            let view = try await AllianceAPI.query(["type": "Mine"], game: game)
            guard generation == read, game.player == player else { return }
            install(view)
        } catch {
            guard generation == read, !(error is CancellationError) else { return }
            resetIfDenied(error)
            needsRefresh = true
            game.report(error, operation: "Refresh alliance membership")
        }
    }

    private func install(_ view: JSONValue) {
        let next = view["alliance"]
        if detail["summary"]["id"] != next["summary"]["id"] || !Set(detail["permissions"].arrayValue.compactMap(\.stringValue)).isSubset(of: Set(next["permissions"].arrayValue.compactMap(\.stringValue))) {
            drafts.removeAll()
        }
        detail = next
        applications = view["applications"].arrayValue
        loaded = true
        needsRefresh = false
    }

    private func resetIfDenied(_ error: Error) {
        if let status = (error as? OrbitFailure)?.status, [401, 403, 404].contains(status) {
            detail = .null
            applications = []
            loaded = false
            drafts.removeAll()
        }
    }

    func older(game: GameStore) async {
        guard !busy, let cursor = detail["next_post_before"].stringValue else { return }
        let current = detail
        generation += 1
        let read = generation
        loading = true
        defer { if generation == read { loading = false } }
        do {
            let page = try await AllianceAPI.query(["type": "Detail", "alliance": current["summary"]["id"],
                                                   "post_before": .string(cursor)], game: game)["alliance"]
            guard read == generation else { return }
            if page["revision"] != current["revision"] { throw OrbitFailure(site: "ios.alliance.page.changed", message: "", detail: "", status: 409) }
            detail = AllianceRules.appendOlder(current: current, page: page)
        } catch {
            guard generation == read else { return }
            if (error as? OrbitFailure)?.status == 409 {
                await refresh(game: game)
                notice = "The noticeboard changed. Showing the newest notices."
            } else {
                resetIfDenied(error)
                game.report(error, operation: "Load older alliance notices")
            }
        }
    }

    func run(_ action: JSONValue, game: GameStore, expectedRevision: Int? = nil) async -> Bool {
        guard !busy, loaded, let player = game.player, player == bound else { return false }
        let exempt = ["Create", "Join", "Apply", "Withdraw"].contains(action.allianceText("type"))
        let revision = expectedRevision.map { JSONValue.int(Int64($0)) } ?? detail["revision"]
        let operation = action.allianceText("type")
        sending = true
        notice = ""
        defer { sending = false }
        do {
            _ = try await game.allianceCommand(action, expectedRevision: exempt ? nil : revision.intValue)
            guard game.player == player else { return false }
        } catch {
            guard game.player == player else { return false }
            if let status = (error as? OrbitFailure)?.status, [403, 404, 409].contains(status) {
                await reloadAfterCommand(game: game)
            }
            game.report(error, operation: "Alliance · \(operation)")
            return false
        }
        await reloadAfterCommand(game: game)
        switch operation {
        case "Join": notice = "You joined the alliance."
        case "Create": notice = "Alliance created."
        case "Leave": notice = "You left the alliance."
        case "Disband": notice = "Alliance disbanded."
        case "Apply": notice = "Application sent."
        case "Withdraw": notice = "Application withdrawn."
        default: break
        }
        return true
    }

    private func reloadAfterCommand(game: GameStore) async {
        do { install(try await AllianceAPI.query(["type": "Mine"], game: game)) }
        catch {
            // Access may have changed. Do not leave private notices or officer actions on screen.
            loaded = false
            detail = .null
            applications = []
            needsRefresh = true
            game.report(error, operation: "Reload alliance after command")
        }
    }
}
