import AuthenticationServices
import CryptoKit
import Security
import UIKit

struct DeviceCredential {
    private var query: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: Bundle.main.bundleIdentifier ?? "com.unboughtgames.orbitimperium",
         kSecAttrAccount as String: OrbitServer.origin.absoluteString]
    }

    func load() throws -> String? {
        var match = query
        match[kSecReturnData as String] = true
        var result: CFTypeRef?
        let status = SecItemCopyMatching(match as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess, let data = result as? Data, let token = String(data: data, encoding: .utf8), !token.isEmpty
        else { throw failure("load", status) }
        return token
    }

    func save(_ token: String) throws {
        let attrs: [String: Any] = [kSecValueData as String: Data(token.utf8),
                                   kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlockedThisDeviceOnly]
        let update = SecItemUpdate(query as CFDictionary, attrs as CFDictionary)
        if update == errSecSuccess { return }
        guard update == errSecItemNotFound else { throw failure("update", update) }
        let status = SecItemAdd(query.merging(attrs) { _, new in new } as CFDictionary, nil)
        guard status == errSecSuccess else { throw failure("save", status) }
    }

    func clear() throws {
        let status = SecItemDelete(query as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else { throw failure("remove", status) }
    }

    private func failure(_ operation: String, _ status: OSStatus) -> OrbitFailure {
        OrbitFailure(site: "ios.keychain.\(operation)", message: "Unlock this device and try again to access your Orbit session.",
                     detail: "Keychain \(operation) returned \(status)")
    }
}

struct NativeSignInAttempt {
    let verifier: String
    let state: String

    init() throws {
        func random() throws -> String {
            var bytes = [UInt8](repeating: 0, count: 32)
            guard SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes) == errSecSuccess else {
                throw OrbitFailure.invalid("ios.login.entropy", "Unable to create sign-in attempt")
            }
            return Self.base64url(Data(bytes))
        }
        verifier = try random()
        state = try random()
    }

    private static func base64url(_ data: Data) -> String {
        data.base64EncodedString().replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }

    var start: URL {
        var c = URLComponents(url: OrbitServer.origin, resolvingAgainstBaseURL: false)!
        c.path = "/v1/auth/native/login"
        let challenge = Self.base64url(Data(SHA256.hash(data: Data(verifier.utf8))))
        c.queryItems = [URLQueryItem(name: "state", value: state), URLQueryItem(name: "code_challenge", value: challenge),
                        URLQueryItem(name: "code_challenge_method", value: "S256")]
        return c.url!
    }

    func code(from url: URL) throws -> String {
        let c = URLComponents(url: url, resolvingAgainstBaseURL: false)
        let states = c?.queryItems?.filter { $0.name == "state" } ?? []
        let codes = c?.queryItems?.filter { $0.name == "code" } ?? []
        guard c?.scheme == "orbitimperium", c?.host == "auth", c?.path == "/callback", c?.user == nil,
              c?.password == nil, c?.port == nil, c?.fragment == nil,
              states.count == 1, states.first?.value == state,
              codes.count == 1, let code = codes.first?.value, !code.isEmpty else {
            throw OrbitFailure(site: "ios.login.callback", message: "Orbit couldn’t verify this sign-in. Start sign-in again.",
                               detail: "Unexpected callback destination, state or authorization code")
        }
        return code
    }
}

@MainActor
final class DeviceSignIn: NSObject, ASWebAuthenticationPresentationContextProviding {
    private var session: ASWebAuthenticationSession?
    private var window: UIWindow?

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor { window! }

    func signIn(http: OrbitHTTP) async throws -> String {
        let attempt = try NativeSignInAttempt()
        guard session == nil, let window = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene })
            .first(where: { $0.activationState == .foregroundActive })?.keyWindow else {
            throw OrbitFailure.invalid("ios.login.window", "No active application window to present sign-in")
        }
        self.window = window
        defer { self.session = nil; self.window = nil }
        let callback: URL = try await withCheckedThrowingContinuation { continuation in
            let browser = ASWebAuthenticationSession(url: attempt.start, callbackURLScheme: "orbitimperium") { url, error in
                if let url { continuation.resume(returning: url) }
                else if (error as? ASWebAuthenticationSessionError)?.code == .canceledLogin { continuation.resume(throwing: CancellationError()) }
                else { continuation.resume(throwing: OrbitFailure.invalid("ios.login.browser", "System sign-in returned without a callback")) }
            }
            browser.presentationContextProvider = self
            session = browser
            if !browser.start() { continuation.resume(throwing: OrbitFailure.invalid("ios.login.start", "System sign-in failed to start")) }
        }
        let exchanged = try await http.request("/v1/auth/native/exchange", method: "POST", body: [
            "code": .string(try attempt.code(from: callback)), "code_verifier": .string(attempt.verifier)
        ])
        guard exchanged["token_type"].stringValue?.lowercased() == "bearer",
              let token = exchanged["access_token"].stringValue, !token.isEmpty else {
            throw OrbitFailure.invalid("ios.login.exchange", "Missing bearer credential in exchange response")
        }
        return token
    }
}
