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

    func request(_ path: String, method: String = "GET", token: String? = nil, body: JSONValue? = nil,
                 query: [URLQueryItem] = [], headers: [String: String] = [:]) async throws -> JSONValue {
        var components = URLComponents(url: OrbitServer.origin, resolvingAgainstBaseURL: false)!
        components.path = path
        components.queryItems = query.isEmpty ? nil : query
        var request = URLRequest(url: components.url!)
        request.httpMethod = method
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        if let token { request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        if let body {
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = try JSONEncoder().encode(body)
        }
        for (name, value) in headers { request.setValue(value, forHTTPHeaderField: name) }
        let data: Data
        let response: URLResponse
        do { (data, response) = try await Self.session.data(for: request) }
        catch {
            if Task.isCancelled { throw CancellationError() }
            throw OrbitFailure(site: "ios.http.connection", message: "Orbit couldn’t reach the server. Check your connection and try again.",
                               detail: "\(method) \(path)\nURLSession error \((error as NSError).code)")
        }
        guard let http = response as? HTTPURLResponse else { throw OrbitFailure.invalid("ios.http.response", "\(method) \(path) lacked HTTP response") }
        let value = try? JSONDecoder().decode(JSONValue.self, from: data)
        guard (200..<300).contains(http.statusCode) else {
            let raw = value?["code"].stringValue ?? ""
            let safe = raw.range(of: #"^[A-Za-z][A-Za-z0-9_]{0,63}$"#, options: .regularExpression) != nil ? raw : "Unknown"
            let message = http.statusCode == 401 ? "Your session ended. Sign in to continue." :
                (http.statusCode >= 500 ? "The server is temporarily unavailable. Try again shortly." : "Orbit couldn’t complete this request. Refresh and try again.")
            throw OrbitFailure(site: "ios.http.status", message: message, detail: "\(method) \(path)\nHTTP \(http.statusCode) · \(safe)",
                               status: http.statusCode, serverCode: safe)
        }
        if data.isEmpty { return .null }
        guard let value else { throw OrbitFailure.invalid("ios.http.json", "\(method) \(path) returned invalid JSON") }
        return value
    }
}
