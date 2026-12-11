import Foundation

extension GameStore {
    static let allianceHeaders = ["X-Orbit-Alliance-Wars": "1", "X-Orbit-Alliance-Presentation": "1", "X-Orbit-Insignia": "5"]

    func socialQuery(_ query: JSONValue) async throws -> JSONValue {
        try await read("social/query", fields: ["query": query], headers: ["X-Orbit-Alliance-Wars": "1"])
    }

    func allianceQuery(_ query: JSONValue) async throws -> JSONValue {
        try await read("alliances/query", fields: ["query": query], headers: Self.allianceHeaders)
    }

    func allianceMedia(alliance: String, action: JSONValue) async throws -> JSONValue {
        guard let player else { throw CancellationError() }
        guard UUID(uuidString: alliance) != nil else { throw OrbitFailure.invalid("ios.alliance.media.id", "Invalid alliance ID") }
        let context: JSONValue = ["binding": player.json, "request_id": .string(UUID().uuidString.lowercased())]
        let result = try await request("\(player.base)/alliances/media", method: "POST",
                                       body: ["context": context, "alliance": .string(alliance), "action": action])
        guard self.player == player else { throw CancellationError() }
        guard case .array = result["media"] else { throw OrbitFailure.invalid("ios.alliance.media.library", "Missing media list") }
        return result
    }

    func uploadAllianceMedia(alliance: String, id: String, data: Data) async throws -> JSONValue {
        guard let player else { throw CancellationError() }
        guard UUID(uuidString: alliance) != nil, UUID(uuidString: id) != nil else {
            throw OrbitFailure.invalid("ios.alliance.media.uploadID", "Invalid alliance or media ID")
        }
        let path = "\(player.base)/alliances/\(alliance)/media/\(id)/content"
        let bytes = try await requestBytes(path, method: "PUT", data: data, query: [.init(name: "epoch", value: player.epoch)])
        guard self.player == player else { throw CancellationError() }
        guard let result = try? JSONDecoder().decode(JSONValue.self, from: bytes),
              result["media"].arrayValue.contains(where: { $0["id"].stringValue == id && $0["state"] == "ready" }) else {
            throw OrbitFailure.invalid("ios.alliance.media.upload", "Uploaded media was absent from ready library")
        }
        return result
    }

    func reportUnreadCount() async throws -> Int {
        let reply = try await read("reports", fields: [
            "cursor": .null, "limit": 1, "include_hidden": false, "kind": .null,
            "filter": ["hidden": false, "unread_only": true, "starred_only": false, "sort": "newest"]
        ])
        guard let count = reply["data"]["unread_count"].intValue, (0...99).contains(count) else {
            throw OrbitFailure.invalid("ios.inbox.badge.reports", "Missing or invalid global unread report count")
        }
        return count
    }
}
