import Foundation

struct EmpireUpdate {
    let cursor: String?
    let minimumRevision: UInt64?
    let reset: Bool

    /// A successful read can still come from a replica behind the event watermark.
    @MainActor
    func synchronize(revision: () -> UInt64, reload: (String?) async throws -> Void,
                     waitForReplica: () async throws -> Void = { try await Task.sleep(for: .seconds(1)) }) async throws {
        if reset { try await reload(nil) }
        guard let minimumRevision else { return }
        while revision() < minimumRevision {
            try Task.checkCancellation()
            try await reload(String(minimumRevision))
            if revision() < minimumRevision { try await waitForReplica() }
        }
    }
}

/// Orbit sends UTF-8 event-stream frames. Keep incomplete frames across chunks
/// and discard keepalives without initiating a game read.
struct EmpireUpdateParser {
    private var line: [UInt8] = []
    private var size = 0
    private var event = ""
    private var id: String?
    private var data: [String] = []

    mutating func consume(_ byte: UInt8, binding: PlayerBinding) throws -> EmpireUpdate? {
        size += 1
        guard size <= 256 * 1024 else { throw OrbitFailure.invalid("ios.updates.size", "Update frame exceeded 256 KiB") }
        guard byte == 10 else { line.append(byte); return nil }
        if line.last == 13 { line.removeLast() }
        if line.isEmpty {
            defer { self = Self() }
            guard event == "game-update" else { return nil }
            let value = try JSONDecoder().decode(JSONValue.self, from: Data(data.joined(separator: "\n").utf8))
            guard try PlayerBinding(value["binding"]) == binding, id == value["cursor"].stringValue,
                  id?.contains("\0") != true else { throw OrbitFailure.invalid("ios.updates.binding", "Unexpected update binding or cursor") }
            let payload = value["event"]
            let revision = payload["type"] == "Outcome" ? payload["receipt"]["minimum_viewer_revision"] : payload["minimum_viewer_revision"]
            return EmpireUpdate(cursor: id, minimumRevision: revision.stringValue.flatMap(UInt64.init), reset: payload["type"] == "Reset")
        }
        defer { line.removeAll(keepingCapacity: true) }
        guard let field = String(bytes: line, encoding: .utf8) else { throw OrbitFailure.invalid("ios.updates.utf8", "Invalid UTF-8 event field") }
        let parts = field.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
        guard parts.count == 2 else { return nil }
        let value = String(parts[1].first == " " ? parts[1].dropFirst() : parts[1])
        switch parts[0] {
        case "event": event = value
        case "id": id = value
        case "data": data.append(value)
        default: break
        }
        return nil
    }
}
