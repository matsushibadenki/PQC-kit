import LocalAuthentication
import PQCKit
@testable import PQCKitKeychain
import Security
import XCTest

final class KeychainRoundTripTests: XCTestCase {
    func testKeychainRoundTrip() throws {
        let service = "org.pqckit.tests.\(UUID().uuidString)"
        let store = SeedKeychain(service: service)
        let account = "テスト"
        let signer = try Signer()
        let recipient = try Recipient()
        let context = LAContext()
        context.interactionNotAllowed = true

        try store.save(recipient, account: account)
        defer { try? store.remove(.recipient, account: account, context: context) }
        try store.save(signer, account: account)
        defer { try? store.remove(.signer, account: account, context: context) }
        XCTAssertThrowsError(try store.save(Signer(), account: account)) {
            XCTAssertEqual($0 as? SeedKeychainError, .alreadyExists)
        }

        let reopened = SeedKeychain(service: service)
        let message = Data([0, 128, 255])
        let envelope = try seal(message, to: recipient.publicKey)
        let restored = try reopened.restoreRecipient(account: account, context: context)
        XCTAssertEqual(try restored.open(envelope), message)
        let signature = try reopened.restoreSigner(account: account, context: context).sign(message)
        XCTAssertTrue(verify(signature, for: message, publicKey: signer.publicKey))

        try reopened.remove(.signer, account: account, context: context)
        XCTAssertThrowsError(try reopened.restoreSigner(account: account, context: context)) {
            XCTAssertEqual($0 as? SeedKeychainError, .credentialUnavailable(errSecItemNotFound))
        }
        XCTAssertEqual(try reopened.restoreRecipient(account: account, context: context).publicKey, recipient.publicKey)

        // The only remaining item in this unique test service is the recipient seed.
        let item: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service]
        let malformed = [kSecValueData as String: Data([0])]
        XCTAssertEqual(SecItemUpdate(item as CFDictionary, malformed as CFDictionary), errSecSuccess)
        XCTAssertThrowsError(try reopened.restoreRecipient(account: account, context: context)) {
            XCTAssertEqual($0 as? SeedKeychainError, .cryptographicFailure)
        }
    }
}

// The simulator supplies the real Keychain. Only the OS approval outcome is scripted.
private final class LoginProbe: @unchecked Sendable {
    private let lock = NSLock()
    private var contexts: [LAContext] = []
    private var reads = 0
    private var submissions = 0

    func authenticate(_ context: LAContext) throws -> Bool {
        try lock.withLock {
            XCTAssertFalse(contexts.contains { $0 === context })
            XCTAssertEqual(context.touchIDAuthenticationAllowableReuseDuration, 0)
            contexts.append(context) // Keep the identities alive for the entire test.
            if contexts.count == 2 { return true }
            throw LAError(.userCancel)
        }
    }

    func read(_ query: CFDictionary) {
        lock.withLock {
            let context = (query as NSDictionary)[kSecUseAuthenticationContext] as? LAContext
            XCTAssertEqual(contexts.count, 2)
            XCTAssertTrue(context != nil && context === contexts.last)
            reads += 1
        }
    }

    func submitted() { lock.withLock { submissions += 1 } }
    func check(prompts: Int, signed: Int) {
        lock.withLock {
            XCTAssertEqual(contexts.count, prompts)
            XCTAssertEqual(reads, signed)
            XCTAssertEqual(submissions, signed)
        }
    }
}

extension KeychainRoundTripTests {
    func testPerLoginApprovalAgainstRust() async throws {
        guard let address = ProcessInfo.processInfo.environment["PQC_SWIFT_LOGIN_ORIGIN"] else {
            throw XCTSkip("Run tests/ios-simulator.py --login-server to start the Rust service")
        }
        let origin = try XCTUnwrap(URL(string: address))
        let probe = LoginProbe()
        let system = KeychainItems()
        let store = SeedKeychain(service: "org.pqckit.login-test." + UUID().uuidString,
                                 items: KeychainItems(read: { query in
            probe.read(query)
            return system.read(query)
        }))
        // The frozen interoperability fixture is enrolled by the test server.
        func saveFixture() throws -> Data {
            let signer = try Signer(seed: Data(0..<64))
            try store.save(signer, account: "device")
            return signer.publicKey
        }
        let publicKey = try saveFixture()
        defer { try? store.remove(.signer, account: "device") }
        var client = try KeychainLoginClient(store: store, keyAccount: "device", account: "alice",
                                             origin: origin, publicKey: publicKey)
        client.authenticate = { context, _ in try probe.authenticate(context) }
        let send = client.send
        client.send = { request in
            if request.url?.path == "/login/verify" { probe.submitted() }
            return try await send(request)
        }
        for attempt in 1...3 {
            do {
                let grant = try await client.login(localizedReason: "Authenticate test login")
                XCTAssertEqual(attempt, 2)
                XCTAssertEqual(grant.expiresIn, 900)
                var request = URLRequest(url: origin.appendingPathComponent("me"))
                request.setValue("Bearer " + grant.accessToken, forHTTPHeaderField: "Authorization")
                let (data, response) = try await URLSession.shared.data(for: request)
                XCTAssertEqual((response as? HTTPURLResponse)?.statusCode, 200)
                XCTAssertEqual(try JSONDecoder().decode([String: String].self, from: data), ["account": "alice"])
            } catch SeedKeychainError.userCancelled {
                XCTAssertNotEqual(attempt, 2)
            }
            probe.check(prompts: attempt, signed: attempt == 1 ? 0 : 1)
        }
    }
}
