import Foundation

/// Only known binding fields travel back to the server. New response fields are additive.
struct PlayerBinding: Hashable {
    let account: String
    let player: String
    let universe: String
    let epoch: String

    init(_ value: JSONValue) throws {
        func field(_ name: String) throws -> String {
            guard let raw = value[name].stringValue, let id = UUID(uuidString: raw) else {
                throw OrbitFailure.invalid("ios.binding.field", "Invalid \(name) identifier")
            }
            return id.uuidString.lowercased()
        }
        account = try field("account")
        player = try field("player")
        universe = try field("universe")
        epoch = try field("epoch")
    }
    var json: JSONValue { ["account": .string(account), "player": .string(player), "universe": .string(universe), "epoch": .string(epoch)] }
    var base: String { "/v1/universes/\(universe)" }
}

enum CommunityCommand: String, Codable {
    case social
    case alliances
    case profile
    case newspaper

    func accepts(_ result: JSONValue) -> Bool {
        func nullableUUID(_ value: JSONValue?) -> Bool {
            guard let value else { return false }
            return value == .null || value.stringValue.flatMap(UUID.init(uuidString:)) != nil
        }
        switch self {
        case .newspaper: return result["id"].stringValue.flatMap(UUID.init(uuidString:)) != nil
        case .profile: return result["ok"] == true
        case .social: return nullableUUID(result.objectValue["message"])
        case .alliances:
            guard nullableUUID(result.objectValue["alliance"]), let rev = result.objectValue["revision"] else { return false }
            return rev == .null || (rev.intValue.map { $0 >= 0 } ?? false)
        }
    }
}

struct SavedOrder: Codable, Equatable {
    let created: Int64
    let payload: JSONValue
    // Absent in journals written by the original gameplay-only alpha.
    let community: CommunityCommand?

    private static func identity(at millis: Int64) -> (gameplay: String, presence: String) {
        var bytes = UUID().uuid
        for i in 0..<6 {
            withUnsafeMutableBytes(of: &bytes) { $0[i] = UInt8(truncatingIfNeeded: millis >> ((5-i)*8)) }
        }
        bytes.6 = (bytes.6 & 0x0f) | 0x70
        let id = UUID(uuid: bytes).uuidString.lowercased()
        bytes.15 ^= 1
        return (id, UUID(uuid: bytes).uuidString.lowercased())
    }

    static func bodyVisit(_ id: String, binding: PlayerBinding, now: Date) -> JSONValue {
        let commandID = identity(at: Int64(now.timeIntervalSince1970 * 1_000)).presence
        return ["protocol": 4, "binding": binding.json, "command_id": .string(commandID),
                "command": ["type": "World", "action": ["type": "RecordForegroundPresence", "body": .string(id),
                                                        "cause": "BodyVisit", "paired_command_id": .null]]]
    }

    init(community: CommunityCommand, action: JSONValue, expectedRevision: Int?, binding: PlayerBinding, now: Date) {
        self.community = community
        created = Int64((now.timeIntervalSince1970 * 1000).rounded(.down))
        let id = Self.identity(at: created)
        var envelope: [String: JSONValue] = [
            "context": ["binding": binding.json, "request_id": .string(UUID().uuidString.lowercased())],
            "command_id": .string(id.gameplay), "action": action
        ]
        if community == .alliances || community == .profile { envelope["expected_revision"] = expectedRevision.map { .int(Int64($0)) } ?? .null }
        payload = .object(envelope)
    }

    /// Pair presence with the command’s authoritative body, as required by the engine.
    /// Empire-wide actions (including report preferences) have no body.
    private static func commandBody(_ command: JSONValue, overview: JSONValue) -> JSONValue {
        switch command["type"] {
        case "SetProduction", "StartUpgrade", "StartDemolition", "StartManufacture": return command["body"]
        case "StartResearch": return command["host"]
        case "TrimDevelopmentQueue":
            if let building = overview["constructions"].arrayValue.first(where: { $0["id"] == command["operation"] }) {
                return building["body"]
            }
            let research = overview["progression"]["research_operation"]
            return research["id"] == command["operation"] ? research["host"] : .null
        case "CancelConstruction":
            return overview["constructions"].arrayValue.first { $0["id"] == command["operation"] }?["body"] ?? .null
        case "CancelResearch":
            let work = overview["progression"]["research_operation"]
            return work["id"] == command["operation"] ? work["host"] : .null
        case "World":
            let action = command["action"]
            switch action["type"] {
            case "LaunchFleet", "LaunchMissiles": return action["intent"]["origin"]
            case "RecallMission":
                return overview["missions"]["fleets"].arrayValue.first { $0["id"] == action["fleet"] }?["intent"]["origin"] ?? .null
            case "JumpShips": return action["intent"]["source"]
            case "SupplyHoldingFleet": return action["intent"]["source_planet"]
            case "ScanPlanet": return action["source_moon"]
            case "RenamePlanet", "AbandonPlanet", "ScrapMissiles": return action["body"]
            default: return .null
            }
        default: return .null
        }
    }

    init(command: JSONValue, overview: JSONValue, binding: PlayerBinding, now: Date) {
        community = nil
        created = Int64((now.timeIntervalSince1970 * 1000).rounded(.down))
        let (gameplayID, presenceID) = Self.identity(at: created)
        let gameplay: JSONValue = ["protocol": 4, "binding": binding.json, "command_id": .string(gameplayID), "command": command]
        let gesture: JSONValue = ["type": "RecordForegroundPresence", "body": Self.commandBody(command, overview: overview),
                                  "cause": "GameplayGesture", "paired_command_id": .string(gameplayID)]
        let presence: JSONValue = ["protocol": 4, "binding": binding.json, "command_id": .string(presenceID),
                                   "command": ["type": "World", "action": gesture]]
        payload = ["presence": presence, "gameplay": gameplay]
    }
    func gameplayCommandType(on body: JSONValue) -> String? {
        let command = payload["gameplay"]["command"]
        guard community == nil, body != .null, command["body"] == body else { return nil }
        return command["type"].stringValue
    }

    var wirePayload: JSONValue {
        // The archive endpoint binds the player in its path. Keep context only in the local journal.
        community == .profile ? .object(payload.objectValue.filter { $0.key != "context" }) : payload
    }

    var id: String { (community == nil ? payload["gameplay"] : payload)["command_id"].stringValue ?? "" }
    var binding: JSONValue { (community == nil ? payload["gameplay"] : payload["context"])["binding"] }
    func mayReplay(serverMilliseconds: Int64) -> Bool {
        created <= serverMilliseconds + 30_000 && serverMilliseconds < created + 900_000
    }
}

struct OrderJournal {
    private let file: URL

    init(binding: PlayerBinding, directory: URL? = nil) throws {
        var root = try directory ?? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask,
                                                             appropriateFor: nil, create: true).appendingPathComponent("Orders")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try root.setResourceValues(values)
        // Include the player/universe, but detect an epoch change before reconciling the saved identity.
        file = root.appendingPathComponent("\(binding.account)-\(binding.universe)-\(binding.player).json")
    }

    func load() throws -> SavedOrder? {
        do { return try JSONDecoder().decode(SavedOrder.self, from: Data(contentsOf: file)) }
        catch let error as CocoaError where error.code == .fileReadNoSuchFile { return nil }
    }

    func save(_ order: SavedOrder) throws {
        try JSONEncoder().encode(order).write(to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    }

    func clear() throws {
        do { try FileManager.default.removeItem(at: file) }
        catch let error as CocoaError where error.code == .fileNoSuchFile { }
    }
}
