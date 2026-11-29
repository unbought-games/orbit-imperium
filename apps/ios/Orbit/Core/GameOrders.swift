import Foundation

extension GameStore {
    func submit(command: JSONValue) async throws -> JSONValue {
        guard !isSubmitting, !pendingCommand, let player, let journal else {
            throw OrbitFailure(site: "ios.order.inflight", message: "Orbit is checking your previous order. Wait for its result before placing another.",
                               detail: "Order submission blocked until the saved order is resolved")
        }
        isSubmitting = true
        defer { isSubmitting = false }
        let order = SavedOrder(command: command, origin: selectedBodyID, binding: player, now: serverNow)
        // The write must succeed before URLSession receives the first byte of the order.
        do { try journal.save(order) }
        catch {
            throw OrbitFailure(site: "ios.order.save", message: "Orbit couldn’t save this order on your device. Free some storage and try again.",
                               detail: "Order journal write failed before submission (\((error as NSError).code))")
        }
        saved = order
        pendingCommand = true
        let initial: JSONValue
        do { initial = try await send(order, player: player) }
        catch {
            if self.player == player, let e = error as? OrbitFailure, let s = e.status,
               (400..<500).contains(s), ![401, 408, 429].contains(s), e.serverCode != "COMMAND_IN_FUTURE" {
                try finish(order)
                throw e
            }
            throw uncertain(order)
        }
        var receipt = initial
        for _ in 0..<6 {
            if let result = try await apply(receipt, order: order, player: player) { return result }
            try await Task.sleep(for: .milliseconds(400))
            do { receipt = try await lookup(order, player: player) }
            catch { throw uncertain(order) }
        }
        if let result = try await apply(receipt, order: order, player: player) { return result }
        throw uncertain(order)
    }

    func reconcile() async {
        guard !isSubmitting, let order = saved, let player else { return }
        isSubmitting = true
        defer { isSubmitting = false }
        do {
            guard try PlayerBinding(order.binding) == player else { try retire(order, reason: "Universe epoch changed"); return }
            let receipt: JSONValue
            do { receipt = try await lookup(order, player: player) }
            catch let e as OrbitFailure where e.status == 404 && e.serverCode == "NotFound" {
                // A missing receipt can race admission. Revalidate the binding and server clock,
                // then send precisely the original IDs and terms. Never mint a replacement.
                let rid = UUID().uuidString.lowercased()
                let fresh = try await request("\(player.base)/binding", query: [.init(name: "request_id", value: rid)])
                guard self.player == player, fresh["request_id"].stringValue == rid else { throw CancellationError() }
                guard fresh["protocol"] == 4, try PlayerBinding(fresh["binding"]) == player else {
                    try retire(order, reason: "Current protocol or binding changed")
                    return
                }
                guard let now = fresh["sampled_at"].intValue else { throw OrbitFailure.invalid("ios.order.clock", "Binding lacks sampled_at") }
                if Int64(now) >= order.created + 900_000 { try retire(order, reason: "Original submission window closed"); return }
                guard order.mayReplay(serverMilliseconds: Int64(now)) else { return }
                receipt = try await send(order, player: player)
            }
            _ = try await apply(receipt, order: order, player: player)
        } catch let e as OrbitFailure where ["COMMAND_EXPIRED", "COMMAND_HISTORY_EXPIRED"].contains(e.serverCode) {
            do { try retire(order, reason: e.serverCode ?? "Expired") }
            catch { report(error, operation: "Check previous order") }
        } catch { report(error, operation: "Check previous order") }
    }

    private func send(_ order: SavedOrder, player: PlayerBinding) async throws -> JSONValue {
        try await request("\(player.base)/commands", method: "POST", body: order.payload)
    }
    private func lookup(_ order: SavedOrder, player: PlayerBinding) async throws -> JSONValue {
        try await request("\(player.base)/commands/\(order.id)", query: [.init(name: "epoch", value: player.epoch)])
    }

    private func apply(_ receipt: JSONValue, order: SavedOrder, player: PlayerBinding) async throws -> JSONValue? {
        guard self.player == player, saved == order else { throw CancellationError() }
        guard receipt["protocol"] == 4, try PlayerBinding(receipt["binding"]) == player,
              receipt["command_id"].stringValue == order.id else { throw OrbitFailure.invalid("ios.order.receipt", "Unexpected receipt identity") }
        switch receipt["status"] {
        case "Pending": return nil
        case "Rejected":
            let code = receipt["code"].stringValue ?? "Unknown"
            try finish(order)
            let guidance: String
            switch code {
            case "InsufficientResources": guidance = "This colony has too few resources for that order. Review its balances and try again."
            case "QuoteChanged", "SettingsChanged": guidance = "The terms changed. Review a fresh quote before placing this order."
            case "QueueCapacity", "ActiveConstruction", "ResearchActive": guidance = "The queue is busy. Check the active orders before trying again."
            default: guidance = "The server declined this order. Review the current requirements and try again."
            }
            throw OrbitFailure(site: "ios.order.rejected", message: guidance, detail: "Order \(order.id) rejected · \(code)", serverCode: code)
        case "Committed":
            guard let minimum = receipt["minimum_viewer_revision"].stringValue, let target = UInt64(minimum) else {
                throw OrbitFailure.invalid("ios.order.revision", "Committed receipt lacks minimum revision")
            }
            try await reloadView(minimum: minimum)
            guard self.player == player, let observed = UInt64(revision), observed >= target else { return nil }
            try finish(order)
            return receipt
        default: throw OrbitFailure.invalid("ios.order.status", "Unsupported receipt status")
        }
    }

    private func finish(_ order: SavedOrder) throws {
        guard saved == order, let journal else { throw CancellationError() }
        try journal.clear()
        saved = nil
        pendingCommand = false
        if issue?.site == "ios.order.uncertain" { issue = nil }
    }

    private func retire(_ order: SavedOrder, reason: String) throws {
        try finish(order)
        issue = OrbitFailure(site: "ios.order.history", message: "Orbit could no longer verify the earlier order. Check your empire before placing it again.",
                             detail: "\(reason)\nOriginal order \(order.id)")
    }

    private func uncertain(_ order: SavedOrder) -> OrbitFailure {
        OrbitFailure(site: "ios.order.uncertain", message: "Orbit is checking whether your order arrived. Reconnect to see its result.",
                     detail: "No final visible outcome for order \(order.id). Original envelope saved.")
    }
}
