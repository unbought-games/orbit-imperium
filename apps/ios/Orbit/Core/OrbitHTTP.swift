import Foundation

enum OrbitServer {
    #if ORBIT_LOCAL
    static let origin = URL(string: "http://127.0.0.1:48180")!
    #else
    static let origin = URL(string: "https://orbitimperium.com")!
    #endif
}

struct OrbitFailure: Error, Identifiable {
    let id = UUID()
    let site: String
    let message: String
    let detail: String
    var status: Int? = nil
    var serverCode: String? = nil

    static func invalid(_ site: String, _ condition: String) -> Self {
        Self(site: site, message: "Orbit received an unexpected response. Refresh and try again.", detail: condition)
    }

    static func describe(_ error: Error, operation: String) -> Self {
        if let failure = error as? Self {
            return Self(site: failure.site, message: failure.message, detail: "\(operation)\n\(failure.detail)",
                        status: failure.status, serverCode: failure.serverCode)
        }
        let ns = error as NSError
        return Self(site: "ios.operation.failed", message: "Orbit couldn’t finish this action. Try again.",
                    detail: "\(operation)\n\(ns.domain) (\(ns.code))")
    }

    var report: String {
        let info = Bundle.main.infoDictionary ?? [:]
        return "\(site)\n\(detail)\nApp \(info["CFBundleShortVersionString"] ?? "?") (\(info["CFBundleVersion"] ?? "?"))\nServer \(OrbitServer.origin.host ?? "?")"
    }
}

/// Explicit bearer requests never use browser cookies or follow a redirect with a credential.
private final class OrbitRedirectPolicy: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

struct OrbitHTTP {
    private static let session: URLSession = {
        let c = URLSessionConfiguration.ephemeral
        c.httpShouldSetCookies = false
        c.urlCredentialStorage = nil
        c.urlCache = nil
        return URLSession(configuration: c, delegate: OrbitRedirectPolicy(), delegateQueue: nil)
    }()

    func updates(for binding: PlayerBinding, token: String, after cursor: String?) async throws -> URLSession.AsyncBytes {
        var url = URLComponents(url: OrbitServer.origin, resolvingAgainstBaseURL: false)!
        url.path = binding.base + "/updates"
        url.queryItems = [URLQueryItem(name: "epoch", value: binding.epoch)]
        var request = URLRequest(url: url.url!)
        request.setValue("Bearer " + token, forHTTPHeaderField: "Authorization")
        request.setValue("text/event-stream", forHTTPHeaderField: "Accept")
        request.setValue(cursor, forHTTPHeaderField: "Last-Event-ID")
        let (stream, response) = try await Self.session.bytes(for: request)
        guard let http = response as? HTTPURLResponse, http.statusCode == 200, http.mimeType == "text/event-stream" else {
            stream.task.cancel()
            throw OrbitFailure.invalid("ios.updates.stream", "Expected a successful event-stream response")
        }
        return stream
    }

    func request(_ path: String, method: String = "GET", token: String? = nil, body: JSONValue? = nil,
                 query: [URLQueryItem] = [], headers: [String: String] = [:]) async throws -> JSONValue {
        let payload = try body.map { try JSONEncoder().encode($0) }
        let data = try await bytes(path, method: method, token: token, body: payload, query: query, headers: headers,
                                   contentType: "application/json", accept: "application/json")
        guard !data.isEmpty else { return .null }
        do { return try JSONDecoder().decode(JSONValue.self, from: data) }
        catch { throw OrbitFailure.invalid("ios.http.json", "\(method) \(Self.diagnosticPath(path)) returned invalid JSON") }
    }

    static func diagnosticPath(_ path: String) -> String {
        // Invitation and report-sharing links contain capability tokens.
        for part in ["/shared-reports/", "/invitations/"] {
            if let marker = path.range(of: part) { return String(path[..<marker.upperBound]) + "[redacted]" }
        }
        return path
    }

    func bytes(_ path: String, method: String, token: String?, body: Data?, query: [URLQueryItem],
               headers: [String: String] = [:], contentType: String = "application/octet-stream",
               accept: String = "*/*") async throws -> Data {
        var components = URLComponents(url: OrbitServer.origin, resolvingAgainstBaseURL: false)!
        components.path = path
        components.queryItems = query.isEmpty ? nil : query
        guard path.hasPrefix("/"), let url = components.url else { throw OrbitFailure.invalid("ios.http.path", "Invalid service path") }
        var request = URLRequest(url: url)
        request.httpMethod = method
        request.setValue(accept, forHTTPHeaderField: "Accept")
        if let token { request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        if let body {
            request.setValue(contentType, forHTTPHeaderField: "Content-Type")
            request.httpBody = body
        }
        for (name, value) in headers { request.setValue(value, forHTTPHeaderField: name) }
        let route = Self.diagnosticPath(path)
        let data: Data
        let response: URLResponse
        do { (data, response) = try await Self.session.data(for: request) }
        catch {
            if Task.isCancelled { throw CancellationError() }
            throw OrbitFailure(site: "ios.http.connection", message: "Orbit couldn’t reach the server. Check your connection and try again.",
                               detail: "\(method) \(route)\nURLSession error \((error as NSError).code)")
        }
        guard let http = response as? HTTPURLResponse else { throw OrbitFailure.invalid("ios.http.response", "\(method) \(route) lacked HTTP response") }
        guard (200..<300).contains(http.statusCode) else {
            let value = try? JSONDecoder().decode(JSONValue.self, from: data)
            let raw = value?["code"].stringValue ?? ""
            let safe = raw.range(of: #"^[A-Za-z][A-Za-z0-9_]{0,63}$"#, options: .regularExpression) != nil ? raw : "Unknown"
            let message = http.statusCode == 401 ? "Your session ended. Sign in to continue." :
                (http.statusCode >= 500 ? "The server is temporarily unavailable. Try again shortly." : "Orbit couldn’t complete this request. Refresh and try again.")
            throw OrbitFailure(site: "ios.http.status", message: message, detail: "\(method) \(route)\nHTTP \(http.statusCode) · \(safe)",
                               status: http.statusCode, serverCode: safe)
        }
        return data
    }
}
