import Foundation

/// Only known binding fields travel back to the server. New response fields are additive.
struct PlayerBinding: Equatable {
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

struct SavedOrder: Codable, Equatable {
    let created: Int64
    let payload: JSONValue

    init(command: JSONValue, origin: String, binding: PlayerBinding, now: Date) {
        let millis = Int64((now.timeIntervalSince1970 * 1000).rounded(.down))
        created = millis
        var bytes = UUID().uuid
        for i in 0..<6 {
            withUnsafeMutableBytes(of: &bytes) { $0[i] = UInt8(truncatingIfNeeded: millis >> ((5-i)*8)) }
        }
        bytes.6 = (bytes.6 & 0x0f) | 0x70
        let gameplayID = UUID(uuid: bytes).uuidString.lowercased()
        bytes.15 ^= 1
        let presenceID = UUID(uuid: bytes).uuidString.lowercased()
        let gameplay: JSONValue = ["protocol": 4, "binding": binding.json, "command_id": .string(gameplayID), "command": command]
        let gesture: JSONValue = ["type": "RecordForegroundPresence", "body": origin.isEmpty ? .null : .string(origin),
                                  "cause": "GameplayGesture", "paired_command_id": .string(gameplayID)]
        let presence: JSONValue = ["protocol": 4, "binding": binding.json, "command_id": .string(presenceID),
                                   "command": ["type": "World", "action": gesture]]
        payload = ["presence": presence, "gameplay": gameplay]
    }
    var id: String { payload["gameplay"]["command_id"].stringValue ?? "" }
    var binding: JSONValue { payload["gameplay"]["binding"] }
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
