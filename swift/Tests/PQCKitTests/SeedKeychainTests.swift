import LocalAuthentication
import PQCKit
@testable import PQCKitKeychain
import Security
import XCTest

final class SeedKeychainTests: XCTestCase {
    func testRestoreDistinguishesCancellationUnavailableAndInvalidSeed() {
        let failures: [(OSStatus, SeedKeychainError)] = [
            (errSecUserCanceled, .userCancelled),
            (errSecItemNotFound, .credentialUnavailable(errSecItemNotFound)),
            (errSecInteractionNotAllowed, .credentialUnavailable(errSecInteractionNotAllowed)),
            (errSecAuthFailed, .credentialUnavailable(errSecAuthFailed)),
            (errSecNotAvailable, .credentialUnavailable(errSecNotAvailable)),
            (errSecDataNotAvailable, .credentialUnavailable(errSecDataNotAvailable)),
            (errSecMissingEntitlement, .keychainFailure(errSecMissingEntitlement)),
            (errSecSuccess, .cryptographicFailure)
        ]
        let context = LAContext()
        let expectedContext = ObjectIdentifier(context)
        for (status, expected) in failures {
            let items = KeychainItems(read: { query in
                let contextUsed = (query as NSDictionary)[kSecUseAuthenticationContext] as? LAContext
                XCTAssertEqual(contextUsed.map(ObjectIdentifier.init), expectedContext)
                return (status, Data([0]))
            })
            let store = SeedKeychain(service: "test", items: items)
            XCTAssertThrowsError(try store.restoreSigner(account: "a", context: context)) {
                XCTAssertEqual($0 as? SeedKeychainError, expected)
            }
            XCTAssertThrowsError(try store.restoreRecipient(account: "a", context: context)) {
                XCTAssertEqual($0 as? SeedKeychainError, expected)
            }
        }
    }

    func testProtectionOnInsertAndWriteErrors() throws {
        let key = try Signer()
        for protection in [SeedKeychain.Protection.whenUnlocked, .biometryCurrentSet] {
            let items = KeychainItems(add: { query in
                let attrs = query as NSDictionary
                XCTAssertEqual(attrs[kSecAttrSynchronizable] as? Bool, false)
                XCTAssertEqual(attrs[kSecUseDataProtectionKeychain] as? Bool, true)
                switch protection {
                case .whenUnlocked:
                    XCTAssertEqual(attrs[kSecAttrAccessible] as? String, kSecAttrAccessibleWhenUnlockedThisDeviceOnly as String)
                    XCTAssertNil(attrs[kSecAttrAccessControl])
                case .biometryCurrentSet:
                    XCTAssertNotNil(attrs[kSecAttrAccessControl])
                    XCTAssertNil(attrs[kSecAttrAccessible])
                }
                return errSecInteractionNotAllowed
            })
            let store = SeedKeychain(service: "test", items: items)
            XCTAssertThrowsError(try store.save(key, account: "a", protection: protection)) {
                XCTAssertEqual($0 as? SeedKeychainError, .credentialUnavailable(errSecInteractionNotAllowed))
            }
        }
    }
}
