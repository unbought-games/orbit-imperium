import Foundation

extension GameStore {
    func submit(command: JSONValue) async throws -> JSONValue {
        guard let player else { throw CancellationError() }
        let order = SavedOrder(command: command, overview: overview, binding: player, now: serverNow)
        return try await submit(order, player: player)
    }

    func socialCommand(_ action: JSONValue) async throws -> JSONValue {
        try await communityCommand(.social, action, revision: nil)
    }

    func allianceCommand(_ action: JSONValue, expectedRevision: Int? = nil) async throws -> JSONValue {
        try await communityCommand(.alliances, action, revision: expectedRevision)
    }

    func sendPressTip(_ action: JSONValue) async throws {
        _ = try await communityCommand(.newspaper, action, revision: nil)
    }

    func updateIdentity(_ identity: JSONValue, revision: Int) async throws {
        _ = try await communityCommand(.profile, ["type": "Identity", "identity": identity], revision: revision)
    }

    private func communityCommand(_ channel: CommunityCommand, _ action: JSONValue, revision: Int?) async throws -> JSONValue {
        guard let player else { throw CancellationError() }
        guard action["type"].stringValue != nil else { throw OrbitFailure.invalid("ios.community.action", "Missing action discriminator") }
        let order = SavedOrder(community: channel, action: action, expectedRevision: revision, binding: player, now: serverNow)
        return try await submit(order, player: player)
    }

    private func submit(_ order: SavedOrder, player: PlayerBinding) async throws -> JSONValue {
        guard !isSubmitting, !pendingCommand, let journal else {
            throw OrbitFailure(site: "ios.order.inflight", message: "Orbit is checking your previous action. Wait for its result before continuing.",
                               detail: "Submission blocked until the saved action is resolved")
        }
        isSubmitting = true
        defer { isSubmitting = false }
        Task { await renewIfActive() }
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
            if let failure = error as? OrbitFailure, failure.status == 401 { throw failure }
            if self.player == player, let e = error as? OrbitFailure, let s = e.status,
               (400..<500).contains(s), ![401, 408, 429].contains(s), e.serverCode != "COMMAND_IN_FUTURE" {
                try finish(order)
                throw e
            }
            throw uncertain(order)
        }
        if let channel = order.community { return try communityResult(initial, channel: channel, order: order, player: player) }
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
            if let channel = order.community {
                // This API uses the original POST for idempotent lookup/replay.
                guard try await canReplay(order, player: player) else { return }
                let result: JSONValue
                do { result = try await send(order, player: player) }
                catch let failure as OrbitFailure where isDefinitiveRecoveryFailure(failure) {
                    // Only the action endpoint can establish this result; binding discovery cannot.
                    try finish(order)
                    throw failure
                }
                _ = try communityResult(result, channel: channel, order: order, player: player)
                return
            }
            let receipt: JSONValue
            do { receipt = try await lookup(order, player: player) }
            catch let e as OrbitFailure where e.status == 404 && e.serverCode == "NotFound" {
                guard try await canReplay(order, player: player) else { return }
                receipt = try await send(order, player: player)
            }
            _ = try await apply(receipt, order: order, player: player)
        } catch let e as OrbitFailure where ["COMMAND_EXPIRED", "COMMAND_HISTORY_EXPIRED"].contains(e.serverCode) {
            do { try retire(order, reason: e.serverCode ?? "Expired") }
            catch { report(error, operation: "Check previous order") }
        } catch { report(error, operation: "Check previous order") }
    }

    private func isDefinitiveRecoveryFailure(_ error: OrbitFailure) -> Bool {
        guard let status = error.status else { return false }
        return (400..<500).contains(status) && ![401, 403, 404, 408, 429].contains(status)
            && !["COMMAND_IN_FUTURE", "COMMAND_EXPIRED", "COMMAND_HISTORY_EXPIRED"].contains(error.serverCode)
    }

    private func canReplay(_ order: SavedOrder, player: PlayerBinding) async throws -> Bool {
        let rid = UUID().uuidString.lowercased()
        let fresh = try await request("\(player.base)/binding", query: [.init(name: "request_id", value: rid)])
        guard self.player == player, saved == order, fresh["request_id"].stringValue == rid else { throw CancellationError() }
        guard fresh["protocol"] == 4, try PlayerBinding(fresh["binding"]) == player else {
            try retire(order, reason: "Current protocol or binding changed")
            return false
        }
        guard let now = fresh["sampled_at"].intValue else { throw OrbitFailure.invalid("ios.order.clock", "Binding lacks sampled_at") }
        if Int64(now) >= order.created + 900_000 {
            try retire(order, reason: "Original submission window closed")
            return false
        }
        return order.mayReplay(serverMilliseconds: Int64(now))
    }

    private func communityResult(_ result: JSONValue, channel: CommunityCommand, order: SavedOrder, player: PlayerBinding) throws -> JSONValue {
        guard self.player == player, saved == order else { throw CancellationError() }
        guard channel.accepts(result), channel == .profile || result["command_id"].stringValue == order.id else {
            throw OrbitFailure.invalid("ios.community.receipt", "\(channel.rawValue) result identity or fields did not match saved action \(order.id)")
        }
        try finish(order)
        invalidateCommunityBadge()
        lastCommunityAction = order.payload["action"]
        communityRevision += 1
        return result
    }

    private func send(_ order: SavedOrder, player: PlayerBinding) async throws -> JSONValue {
        if order.community == .profile {
            return try await request("/v1/empire-profiles/\(player.player)", method: "POST", body: order.wirePayload)
        }
        let leaf = order.community.map { "\($0.rawValue)/commands" } ?? "commands"
        let headers = order.community == .alliances ? GameStore.allianceHeaders : [:]
        return try await request("\(player.base)/\(leaf)", method: "POST", body: order.payload, headers: headers)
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
        OrbitFailure(site: "ios.order.uncertain", message: order.community == nil ? "Orbit is checking whether your order arrived. Reconnect to see its result." : "Orbit is checking your last action. Reconnect to see its result.",
                     detail: "No final visible outcome for order \(order.id). Original envelope saved.")
    }
}
