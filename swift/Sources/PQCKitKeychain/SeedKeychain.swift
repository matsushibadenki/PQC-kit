import Foundation
import LocalAuthentication
import PQCKit
import Security

public enum SeedKeychainError: Error, Equatable {
    case userCancelled
    case credentialUnavailable(OSStatus)
    case cryptographicFailure
    case alreadyExists
    case keychainFailure(OSStatus)

    fileprivate init(status: OSStatus) {
        switch status {
        case errSecUserCanceled: self = .userCancelled
        case errSecItemNotFound, errSecNotAvailable, errSecDataNotAvailable, errSecDatabaseLocked, errSecAuthFailed,
             errSecInteractionNotAllowed, errSecInteractionRequired:
            self = .credentialUnavailable(status)
        case errSecDuplicateItem: self = .alreadyExists
        default: self = .keychainFailure(status)
        }
    }
}

// Keep Security's returned status separate from the data used for key reconstruction.
struct KeychainItems: Sendable {
    var add: @Sendable (CFDictionary) -> OSStatus = { SecItemAdd($0, nil) }
    var read: @Sendable (CFDictionary) -> (OSStatus, Data?) = { query in
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query, &result)
        return (status, result as? Data)
    }
    var delete: @Sendable (CFDictionary) -> OSStatus = { SecItemDelete($0) }
}

public struct SeedKeychain: Sendable {
    public enum Kind: String, Sendable { case recipient, signer }
    public enum Protection: Sendable { case whenUnlocked, biometryCurrentSet }

    private let service: String
    private let items: KeychainItems

    public init(service: String) {
        self.init(service: service, items: KeychainItems())
    }

    init(service: String, items: KeychainItems) {
        self.service = service
        self.items = items
    }

    // Key type is part of the primary key, so both roles can use the same account.
    private func query(_ kind: Kind, _ account: String, _ context: LAContext?) -> [String: Any] {
        var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: "PQCKit/1/\(kind.rawValue)/\(account)",
            kSecAttrSynchronizable as String: false,
            kSecUseDataProtectionKeychain as String: true
        ]
        if let context { query[kSecUseAuthenticationContext as String] = context }
        return query
    }

    public func save(_ recipient: Recipient, account: String, protection: Protection = .whenUnlocked) throws {
        try insert(recipient.exportSeed(), kind: .recipient, account: account, protection: protection)
    }

    public func save(_ signer: Signer, account: String, protection: Protection = .whenUnlocked) throws {
        try insert(signer.exportSeed(), kind: .signer, account: account, protection: protection)
    }

    private func insert(_ seed: Data, kind: Kind, account: String, protection: Protection) throws {
        var attributes = query(kind, account, nil)
        switch protection {
        case .whenUnlocked:
            attributes[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        case .biometryCurrentSet:
            var error: Unmanaged<CFError>?
            guard let acl = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                                                            .biometryCurrentSet, &error) else {
                let status = error.flatMap { OSStatus(exactly: CFErrorGetCode($0.takeRetainedValue())) }
                throw SeedKeychainError(status: status ?? errSecParam)
            }
            attributes[kSecAttrAccessControl as String] = acl
        }
        attributes[kSecValueData as String] = seed
        let status = items.add(attributes as CFDictionary)
        guard status == errSecSuccess else { throw SeedKeychainError(status: status) }
    }

    public func restoreRecipient(account: String, context: LAContext? = nil) throws -> Recipient {
        try restore(.recipient, account, context, Recipient.init(seed:))
    }

    public func restoreSigner(account: String, context: LAContext? = nil) throws -> Signer {
        try restore(.signer, account, context, Signer.init(seed:))
    }

    private func restore<Key>(_ kind: Kind, _ account: String, _ context: LAContext?,
                              _ makeKey: (Data) throws -> Key) throws -> Key {
        var request = query(kind, account, context)
        request[kSecMatchLimit as String] = kSecMatchLimitOne
        request[kSecReturnData as String] = true
        let (status, data) = items.read(request as CFDictionary)
        guard status == errSecSuccess else { throw SeedKeychainError(status: status) }
        guard let data else { throw SeedKeychainError.keychainFailure(errSecDecode) }
        do { return try makeKey(data) }
        catch { throw SeedKeychainError.cryptographicFailure }
    }

    /// Remove just this service, account and key type. An absent item is already removed.
    public func remove(_ kind: Kind, account: String, context: LAContext? = nil) throws {
        let status = items.delete(query(kind, account, context) as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else {
            throw SeedKeychainError(status: status)
        }
    }
}
