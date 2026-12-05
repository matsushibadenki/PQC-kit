import Foundation
import LocalAuthentication
import PQCKit

public enum KeychainLoginError: Error, Equatable {
    case invalidConfiguration
    case invalidResponse
    case httpStatus(Int)
}

public struct LoginGrant: Decodable, Sendable {
    public let accessToken: String
    public let expiresIn: Int

    private enum CodingKeys: String, CodingKey {
        case accessToken = "access_token", expiresIn = "expires_in"
    }
}

private final class LoginRedirects: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
                    completionHandler: @escaping @Sendable (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

// A single login owns this context. The task cancellation handler's only operation is
// invalidate(), which LocalAuthentication supports during an outstanding evaluation.
private final class LoginApproval: @unchecked Sendable {
    let context = LAContext()

    init(reason: String) {
        context.touchIDAuthenticationAllowableReuseDuration = 0
        context.localizedReason = reason
    }
}

/// The account, service origin and enrolled public key are trusted local configuration.
public struct KeychainLoginClient: Sendable {
    private let store: SeedKeychain
    private let keyAccount: String
    private let account: String
    private let keyID: Data
    private let origin: URL

    private static let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.httpCookieStorage = nil
        config.urlCredentialStorage = nil
        config.urlCache = nil
        config.timeoutIntervalForRequest = 10
        return URLSession(configuration: config, delegate: LoginRedirects(), delegateQueue: nil)
    }()

    var send: @Sendable (URLRequest) async throws -> (Data, URLResponse) = { try await session.data(for: $0) }
    var authenticate: @Sendable (LAContext, String) async throws -> Bool = {
        try await $0.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: $1)
    }

    public init(store: SeedKeychain, keyAccount: String, account: String, origin: URL, publicKey: Data) throws {
        guard let parts = URLComponents(url: origin, resolvingAgainstBaseURL: false),
              let host = parts.host, !host.isEmpty,
              parts.scheme == "https" || (parts.scheme == "http" && host == "127.0.0.1"),
              parts.user == nil, parts.password == nil, parts.percentEncodedPath.isEmpty,
              parts.query == nil, parts.fragment == nil, origin.baseURL == nil,
              !keyAccount.isEmpty, (1...255).contains(account.utf8.count),
              origin.absoluteString.utf8.count <= 255 else { throw KeychainLoginError.invalidConfiguration }
        self.store = store
        self.keyAccount = keyAccount
        self.account = account
        self.origin = origin
        self.keyID = try signerKeyID(publicKey)
    }

    /// Supply a nonempty, localized explanation of the login for the OS prompt.
    public func login(localizedReason: String) async throws -> LoginGrant {
        guard !localizedReason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw KeychainLoginError.invalidConfiguration
        }
        try Task.checkCancellation()
        let start = try JSONSerialization.data(withJSONObject: ["account": account, "key_id": Array(keyID)])
        let (json, headers) = try await post("login/challenge", body: start)
        guard let ticket = headers.value(forHTTPHeaderField: "x-login-attempt"), Self.isToken(ticket) else {
            throw KeychainLoginError.invalidResponse
        }
        let challenge = try DeviceChallenge.validated(json, account: account, audience: origin.absoluteString)
        guard keyID.elementsEqual(challenge.keyID) else { throw DeviceAuthError.contextMismatch }
        let proof = try await approvedResponse(to: challenge, reason: localizedReason)
        try Task.checkCancellation()
        let (data, _) = try await post("login/verify", body: proof, ticket: ticket)
        guard let grant = try? JSONDecoder().decode(LoginGrant.self, from: data),
              Self.isToken(grant.accessToken), grant.expiresIn > 0 else { throw KeychainLoginError.invalidResponse }
        return grant
    }

    private func approvedResponse(to challenge: DeviceChallenge, reason: String) async throws -> Data {
        let approval = LoginApproval(reason: reason)
        return try await withTaskCancellationHandler { @Sendable in
            let context = approval.context
            defer { context.invalidate() }
            try Task.checkCancellation()
            do {
                guard try await authenticate(context, reason) else {
                    throw SeedKeychainError.credentialUnavailable(errSecAuthFailed)
                }
            } catch let error as LAError {
                try Task.checkCancellation()
                if error.code == .userCancel { throw SeedKeychainError.userCancelled }
                throw error
            }
            try Task.checkCancellation()
            let signer = try store.restoreSigner(account: keyAccount, context: context)
            try Task.checkCancellation()
            return try challenge.response(using: signer)
        } onCancel: {
            approval.context.invalidate()
        }
    }

    private func post(_ path: String, body: Data, ticket: String? = nil) async throws -> (Data, HTTPURLResponse) {
        var request = URLRequest(url: origin.appendingPathComponent(path))
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let ticket { request.setValue("Bearer " + ticket, forHTTPHeaderField: "Authorization") }
        request.httpBody = body
        let (data, response) = try await send(request)
        guard let http = response as? HTTPURLResponse else { throw KeychainLoginError.invalidResponse }
        guard http.statusCode == 200 else { throw KeychainLoginError.httpStatus(http.statusCode) }
        return (data, http)
    }

    private static func isToken(_ token: String) -> Bool {
        token.utf8.count == 64 && token.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
    }
}
