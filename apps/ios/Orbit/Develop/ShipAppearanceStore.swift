import Foundation
import Combine

/// Owner-bound projection. The production app does not query the experimental hangar.
@MainActor
final class ShipAppearanceStore: ObservableObject {
    #if ORBIT_LOCAL
    static let enabled = true
    #else
    static let enabled = false
    #endif

    @Published private(set) var snapshot: JSONValue = .null
    @Published private(set) var issue: OrbitFailure?
    @Published private(set) var busy = false
    @Published private(set) var loading = false

    private weak var game: GameStore?
    private var owner: PlayerBinding?
    private var current: UUID?
    private var uncertain: [(action: JSONValue, id: UUID)] = []
    private var nextLoad = Date.distantPast
    private var ownsSnapshot: Bool { owner != nil && owner == game?.player }

    func observe(_ game: GameStore) async {
        self.game = game
        if owner != game.player {
            current = nil
            snapshot = .null
            issue = nil
            busy = false
            loading = false
            uncertain.removeAll()
            owner = game.player
        }
        guard Self.enabled, let owner else { return }
        nextLoad = .distantPast
        while !Task.isCancelled && owner == game.player {
            if !busy && !loading && Date() >= nextLoad { _ = await perform(["type": "Load"]) }
            do { try await Task.sleep(for: .seconds(1.5)) } catch { return }
        }
    }

    func canCustomize(_ target: String) -> Bool {
        ownsSnapshot && snapshot["catalog"].arrayValue.contains { $0["target"] == .string(target) && $0["available"] == true }
    }

    func equipment(_ target: String) -> JSONValue {
        guard ownsSnapshot else { return .null }
        return snapshot["equipment"].arrayValue.first { $0["target"] == .string(target) } ?? .null
    }

    func artworkPath(for target: String, width: Int = 400) -> String? {
        let variants = equipment(target)["artwork"]["variants"].arrayValue.filter {
            ($0["width"].intValue ?? 0) > 0 && ($0["height"].intValue ?? 0) > 0 &&
                ($0["url"].stringValue?.hasPrefix("/v1/media/ship-appearances/") == true)
        }.sorted { ($0["width"].intValue ?? 0) < ($1["width"].intValue ?? 0) }
        return (variants.first { ($0["width"].intValue ?? 0) >= width } ?? variants.last)?["url"].stringValue
    }

    @discardableResult
    func perform(_ action: JSONValue) async -> Bool {
        guard Self.enabled, let game, let owner, owner == game.player, !busy else { return false }
        let mutation = action["type"] != "Load"
        if !mutation && loading { return false }
        let id = uncertain.first(where: { $0.action == action })?.id ?? UUID()
        let attempt = UUID()
        current = attempt
        loading = !mutation
        busy = mutation
        if mutation && !uncertain.contains(where: { $0.id == id }) { uncertain.append((action, id)) }
        defer {
            if current == attempt {
                busy = false
                loading = false
                current = nil
                let pending = snapshot["equipment"].arrayValue.contains {
                    ["queued", "rendering", "preparing"].contains($0["render"]["stage"].stringValue ?? "")
                }
                nextLoad = Date().addingTimeInterval(pending ? 1.5 : 30)
            }
        }
        let requestID = JSONValue.string(id.uuidString.lowercased())
        let context: JSONValue = ["binding": owner.json, "request_id": requestID]
        do {
            let result = try await game.request("\(owner.base)/ship-appearances", method: "POST",
                                                body: ["context": context, "action": action])
            guard current == attempt, owner == game.player, !Task.isCancelled else { return false }
            guard try PlayerBinding(result["binding"]) == owner, result["request_id"] == requestID,
                  ["catalog", "dyes", "library", "equipment"].allSatisfy({ if case .array = result[$0] { true } else { false } }) else {
                throw OrbitFailure.invalid("ios.shipyard.appearance.response", "Ship appearance response binding, request ID, or collection shape did not match.")
            }
            snapshot = result
            uncertain.removeAll { $0.id == id }
            if mutation || issue?.site == "ios.shipyard.appearance.load" { issue = nil }
            return true
        } catch {
            guard current == attempt, owner == game.player, !Task.isCancelled else { return false }
            let original = OrbitFailure.describe(error, operation: "Ship appearance · \(action["type"].stringValue ?? "Unknown")")
            let message: String
            switch original.status {
            case 409: message = "This design changed elsewhere. Reload the choices, then review your edits."
            case 403: message = "A choice is no longer available. Reload the palette and choose an available finish."
            case 400: message = "Check the design name and paint selections, then try saving again."
            default: message = mutation ? "The hangar couldn’t confirm your change. Your edits are here. Try again." :
                "The hangar couldn’t load your designs. Try again when the connection returns."
            }
            issue = OrbitFailure(site: mutation ? "ios.shipyard.appearance.change" : "ios.shipyard.appearance.load",
                                 message: message, detail: "\(original.site)\n\(original.detail)",
                                 status: original.status, serverCode: original.serverCode)
            return false
        }
    }

    func clearFeedback() { issue = nil }
}
