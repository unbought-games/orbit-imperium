import Foundation
import Combine

@MainActor
final class GameStore: ObservableObject {
    enum Phase { case opening, signedOut, noMembership, playing, unavailable }
    @Published private(set) var phase: Phase = .opening
    @Published private(set) var overview: JSONValue = .null
    @Published private(set) var settings: JSONValue = .null
    @Published private(set) var selectedBodyID = ""
    @Published private(set) var universeName = "Andromeda"
    @Published var issue: OrbitFailure?
    @Published private(set) var signing = false
    @Published var isSubmitting = false
    @Published var pendingCommand = false

    let baseURL = OrbitServer.origin
    let http = OrbitHTTP()
    private let credential = DeviceCredential()
    private let browser = DeviceSignIn()
    private var token: String?
    private(set) var player: PlayerBinding?
    var journal: OrderJournal?
    var saved: SavedOrder?
    private var deviceTime = ProcessInfo.processInfo.systemUptime
    private var sampleTime = Date()
    private var renewal = -Double.infinity
    private var opening = false
    private var refreshing = false
    private var configuredUniverse: String?
    var serverNow: Date { sampleTime.addingTimeInterval(ProcessInfo.processInfo.systemUptime - deviceTime) }
    var binding: JSONValue { player?.json ?? .null }
    var revision: String { overview["viewer_revision"].stringValue ?? "0" }
    var bodies: [JSONValue] { overview["bodies"].arrayValue }
    var selectedBody: JSONValue { bodies.first { $0["id"].stringValue == selectedBodyID } ?? .null }

    func report(_ error: Error, operation: String) {
        guard !(error is CancellationError) else { return }
        issue = .describe(error, operation: operation)
    }

    private func clearRecovered(_ previous: OrbitFailure?, operations: String...) {
        guard let previous, issue?.id == previous.id else { return }
        if operations.contains(where: { previous.detail.hasPrefix($0 + "\n") }) { issue = nil }
    }

    func activate() async {
        guard !opening, !signing else { return }
        opening = true
        let previous = issue
        defer { opening = false }
        do {
            if token == nil { token = try credential.load() }
            guard token != nil else { phase = .signedOut; return }
            try await bootstrap()
            clearRecovered(previous, operations: "Open empire", "Refresh empire")
            await renewIfActive()
            await reconcile()
        } catch {
            if error is CancellationError { return }
            if player == nil && phase != .signedOut { phase = .unavailable }
            report(error, operation: "Open empire")
        }
    }

    func signIn() async {
        guard !signing else { return }
        signing = true
        do {
            let value = try await browser.signIn(http: http)
            try credential.save(value)
            token = value
            issue = nil
        } catch { report(error, operation: "Sign in") }
        signing = false
        if token != nil { await activate() }
    }

    func signOut() async {
        guard !signing else { return }
        signing = true
        defer { signing = false }
        do {
            if token != nil { _ = try await request("/v1/auth/native/logout", method: "POST") }
            try forgetSession()
        } catch { report(error, operation: "Sign out of this device") }
    }

    private func forgetSession() throws {
        try credential.clear()
        token = nil
        player = nil
        saved = nil
        journal = nil
        pendingCommand = false
        selectedBodyID = ""
        overview = .null
        settings = .null
        configuredUniverse = nil
        renewal = -.infinity
        issue = nil
        phase = .signedOut
    }

    func request(_ path: String, method: String = "GET", body: JSONValue? = nil, query: [URLQueryItem] = [],
                 headers: [String: String] = [:]) async throws -> JSONValue {
        guard let current = token else { throw CancellationError() }
        do {
            let value = try await http.request(path, method: method, token: current, body: body, query: query, headers: headers)
            guard current == token else { throw CancellationError() }
            return value
        } catch {
            guard current == token else { throw CancellationError() }
            if (error as? OrbitFailure)?.status == 401 { try forgetSession() }
            throw error
        }
    }

    func renewIfActive() async {
        let now = ProcessInfo.processInfo.systemUptime
        let previous = issue
        guard token != nil, now - renewal >= 300 else { return }
        renewal = now
        do {
            _ = try await request("/v1/session/renew", method: "POST")
            clearRecovered(previous, operations: "Renew device session")
        }
        catch {
            renewal = -.infinity
            report(error, operation: "Renew device session")
        }
    }

    private func bootstrap() async throws {
        let result = try await request("/v1/bootstrap", headers: ["X-Orbit-Debris-Settings": "1"])["result"]
        if result["status"] == "anonymous" {
            try forgetSession()
            throw OrbitFailure(site: "ios.session.expired", message: "Your session ended. Sign in to continue.", detail: "Bootstrap returned anonymous with device credential")
        }
        guard result["status"] == "authenticated" else { throw OrbitFailure.invalid("ios.bootstrap.auth", "Session lookup unavailable") }
        let game = result["game"]
        if game["status"] == "no_membership" {
            let config = try await request("/v1/auth/config")
            let universes = config["universes"].arrayValue
            guard let hosted = universes.first(where: { $0["universe"] == config["hosted_universe"] }) ??
                universes.first(where: { $0["name"] == "Andromeda" }) ?? (universes.count == 1 ? universes.first : nil),
                  let universe = hosted["universe"].stringValue else { throw OrbitFailure.invalid("ios.bootstrap.universe", "No hosted universe available to join") }
            configuredUniverse = universe
            universeName = hosted["name"].stringValue ?? "Andromeda"
            player = nil
            phase = .noMembership
            return
        }
        guard game["status"] == "ready" else {
            throw OrbitFailure(site: "ios.bootstrap.snapshot", message: "Orbit couldn’t load your empire. Try again shortly.", detail: "Game snapshot unavailable")
        }
        let snapshot = game["snapshot"], candidate = snapshot["candidate"], view = snapshot["view"], rules = snapshot["settings"]
        let b = try PlayerBinding(candidate["binding"])
        let session = result["session"]
        let membership = session["memberships"].arrayValue.first { $0["universe"].stringValue == b.universe && $0["player"].stringValue == b.player }
        let requestID = snapshot["request_id"]
        guard candidate["protocol"] == 4, requestID.stringValue != nil, view["protocol"] == 4, rules["protocol"] == 4,
              try PlayerBinding(view["binding"]) == b, try PlayerBinding(rules["binding"]) == b,
              candidate["request_id"] == requestID, view["request_id"] == requestID, rules["request_id"] == requestID,
              membership != nil, session["account"].stringValue == b.account,
              view["profile_hash"] == rules["profile_hash"], view["speed"] == rules["speed"] else {
            throw OrbitFailure.invalid("ios.bootstrap.binding", "Inconsistent membership, protocol, request, settings or player binding")
        }
        if player != b {
            let storage = try OrderJournal(binding: b)
            let pending = try storage.load()
            player = b
            overview = .null
            journal = storage
            saved = pending
            pendingCommand = pending != nil
            selectedBodyID = UserDefaults.standard.string(forKey: "selected.\(b.account).\(b.universe)") ?? ""
        }
        settings = rules
        universeName = membership?["universe_name"].stringValue ?? "Andromeda"
        try install(view)
        phase = .playing
    }

    func enroll() async {
        guard !signing, let universe = configuredUniverse else { return }
        let previous = issue
        let operation = "Join \(universeName)"
        signing = true
        defer { signing = false }
        do {
            _ = try await request("/v1/auth/enroll", method: "POST", body: ["universe": .string(universe)])
            try await bootstrap()
            clearRecovered(previous, operations: operation)
        } catch { report(error, operation: operation) }
    }

    func selectBody(_ id: String) {
        guard bodies.contains(where: { $0["id"].stringValue == id }), let player else { return }
        selectedBodyID = id
        UserDefaults.standard.set(id, forKey: "selected.\(player.account).\(player.universe)")
    }

    func query(_ leaf: String, fields: [String: JSONValue] = [:]) async throws -> JSONValue {
        try await read(leaf, fields: fields)
    }

    func read(_ leaf: String, fields: [String: JSONValue] = [:], headers: [String: String] = [:]) async throws -> JSONValue {
        guard let player else { throw CancellationError() }
        let rid = JSONValue.string(UUID().uuidString.lowercased())
        let context: JSONValue = ["binding": player.json, "request_id": rid]
        let flat = ["catalog", "overview", "settings"].contains(leaf)
        let payload = flat ? context : .object(fields.merging(["context": context]) { _, correct in correct })
        let value = try await request("\(player.base)/\(leaf)", method: "POST", body: payload, headers: headers)
        guard self.player == player else { throw CancellationError() }
        let rows = leaf == "progression-options/bulk" ? value["options"].arrayValue : [value]
        let verified = try rows.map { row -> JSONValue in
            guard try PlayerBinding(row["binding"]) == player, row["request_id"] == rid,
                  row["protocol"] == .null || row["protocol"] == 4 else {
                throw OrbitFailure.invalid("ios.query.binding", "\(leaf) response identity mismatch")
            }
            var known = row.objectValue
            known["binding"] = player.json
            return .object(known)
        }
        if leaf != "progression-options/bulk" { return verified[0] }
        var batch = value.objectValue
        batch["options"] = .array(verified)
        return .object(batch)
    }

    func refresh() async {
        guard phase == .playing, !refreshing else { return }
        refreshing = true
        let previous = issue
        defer { refreshing = false }
        do {
            try await reloadView()
            clearRecovered(previous, operations: "Open empire", "Refresh empire")
        }
        catch { report(error, operation: "Refresh empire") }
        await reconcile()
    }

    func reloadView(minimum: String? = nil) async throws {
        var headers = ["X-Orbit-View-Metadata": "1"]
        if let minimum { headers["X-Orbit-Minimum-Revision"] = minimum }
        try install(await read("overview", headers: headers))
    }

    private func install(_ view: JSONValue) throws {
        guard let rev = view["viewer_revision"].stringValue.flatMap(UInt64.init),
              let millis = view["sampled_at"].intValue, case .array = view["bodies"] else {
            throw OrbitFailure.invalid("ios.snapshot.view", "Overview lacks bodies, revision or server clock")
        }
        if let previous = UInt64(revision), rev < previous { return }
        if overview["viewer_revision"] == view["viewer_revision"],
           let previous = overview["sampled_at"].intValue, millis < previous { return }
        sampleTime = Date(timeIntervalSince1970: Double(millis)/1000)
        deviceTime = ProcessInfo.processInfo.systemUptime
        overview = view
        if !bodies.contains(where: { $0["id"].stringValue == selectedBodyID }) {
            selectedBodyID = view["homeworld_id"].stringValue.flatMap { id in bodies.contains { $0["id"].stringValue == id } ? id : nil }
                ?? bodies.first?["id"].stringValue ?? ""
        }
    }
}
