import LocalAuthentication
import PQCKit
import PQCKitKeychain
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
