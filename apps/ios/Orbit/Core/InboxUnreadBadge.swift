import Foundation

/// Both counts are recipient-scoped and exclude archived items. Like the web inbox, totals saturate at 99.
struct InboxUnreadBadge: Equatable {
    let social: Int
    let reports: Int
    var total: Int { min(99, social + reports) }

    static func confirmed(_ summary: JSONValue) throws -> Self {
        var total = 0
        for key in ["conversations", "circulars", "applications"] {
            guard let count = summary[key].intValue, (0...99).contains(count) else {
                throw OrbitFailure.invalid("ios.inbox.badge.summary", "Invalid unread count for \(key)")
            }
            total += count
        }
        guard let reports = summary["reports"].intValue, (0...99).contains(reports) else {
            throw OrbitFailure.invalid("ios.inbox.badge.summary", "Invalid unread report count")
        }
        return Self(social: min(total, 99), reports: reports)
    }

    /// Compatibility with a server predating UnreadSummary. A short first page doesn't prove later mail is read.
    static func legacyCount(_ kind: String, fetch: (JSONValue) async throws -> JSONValue) async throws -> Int {
        var unread = Set<String>(), seen = Set<String>()
        var cursor: String?
        repeat {
            var fields: [String: JSONValue] = ["type": .string(kind), "limit": 50, "cursor": cursor.map(JSONValue.string) ?? .null]
            let conversations = kind == "Conversations"
            if !conversations && cursor == nil { fields["include_application_notices"] = true }
            let page = try await fetch(.object(fields))
            let key = conversations ? "conversations" : "circulars"
            guard case let .array(rows) = page[key] else { throw OrbitFailure.invalid("ios.inbox.badge.rows", "Missing \(key)") }
            for row in rows {
                if conversations, row["unread"] == true, let id = row["contact"]["player"].stringValue { unread.insert(id) }
                if !conversations, row["read"] == false, let id = row["id"].stringValue { unread.insert(id) }
            }
            for notice in page["application_notices"].arrayValue where notice["read"] == false {
                if let id = notice["id"].stringValue { unread.insert("application/" + id) }
            }
            if unread.count >= 99 { return 99 }
            guard let next = page.objectValue["next_cursor"], next == .null || next.stringValue != nil else {
                throw OrbitFailure.invalid("ios.inbox.badge.cursor", "Missing or invalid \(key) cursor")
            }
            cursor = next.stringValue
            if let cursor, !seen.insert(cursor).inserted { throw OrbitFailure.invalid("ios.inbox.badge.pagination", "Repeated \(key) cursor") }
        } while cursor != nil
        return unread.count
    }
}
