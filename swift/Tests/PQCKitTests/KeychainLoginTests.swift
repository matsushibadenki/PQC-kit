import Foundation
import LocalAuthentication
import PQCKit
@testable import PQCKitKeychain
import XCTest

final class KeychainLoginTests: XCTestCase {
    private func client() throws -> KeychainLoginClient {
        let key = try Signer().publicKey
        let origin = URL(string: "https://login.example")!
        let store = SeedKeychain(service: "test", items: KeychainItems(read: { _ in
            XCTFail("Read a seed after authentication was cancelled")
            return (errSecItemNotFound, nil)
        }))
        var client = try KeychainLoginClient(store: store, keyAccount: "device", account: "alice",
                                             origin: origin, publicKey: key)
        let challenge = try JSONSerialization.data(withJSONObject: [
            "version": 1, "account": "alice", "audience": origin.absoluteString,
            "key_id": Array(try signerKeyID(key)), "nonce": Array(0..<32),
            "issued_at": 100, "expires_at": 220
        ])
        client.send = { request in
            XCTAssertEqual(request.url?.path, "/login/challenge")
            let headers = ["x-login-attempt": String(repeating: "a", count: 64)]
            return (challenge, HTTPURLResponse(url: origin, statusCode: 200, httpVersion: nil, headerFields: headers)!)
        }
        return client
    }

    func testTaskCancelledDuringApprovalDropsLateSuccess() async throws {
        var client = try client()
        client.authenticate = { _, _ in
            withUnsafeCurrentTask { $0?.cancel() }
            return true
        }
        let login = client
        let task = Task { try await login.login(localizedReason: "Confirm login") }
        do {
            _ = try await task.value
            XCTFail("Accepted an approval after task cancellation")
        } catch is CancellationError {}
    }

    func testInvalidatedOSContextCannotAuthorize() async throws {
        var client = try client()
        let evaluatePolicy = client.authenticate
        client.authenticate = { context, reason in
            context.invalidate()
            return try await evaluatePolicy(context, reason)
        }
        do {
            _ = try await client.login(localizedReason: "Confirm login")
            XCTFail("Accepted an invalidated authentication context")
        } catch is LAError {}
    }
}
