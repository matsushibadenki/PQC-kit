import Foundation

public enum DeviceAuthError: Error {
    case invalidChallenge
    case contextMismatch
}

package struct DeviceChallenge: Decodable, Sendable {
    let nonce: [UInt8]
    package let keyID: [UInt8]
    let issuedAt: UInt64
    let expiresAt: UInt64
    let account: String
    let audience: String

    // A dynamic key lets us see extra fields, which the Rust v1 decoder rejects.
    private struct Field: CodingKey {
        let stringValue: String
        var intValue: Int? { nil }
        init(stringValue: String) { self.stringValue = stringValue }
        init?(intValue: Int) { return nil }
    }

    package init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: Field.self)
        func read<T: Decodable>(_ name: String, as: T.Type) throws -> T {
            try fields.decode(T.self, forKey: Field(stringValue: name))
        }
        func bytes32(_ name: String) throws -> [UInt8] {
            var bytes = try fields.nestedUnkeyedContainer(forKey: Field(stringValue: name))
            guard bytes.count == 32 else { throw DeviceAuthError.invalidChallenge }
            return try (0..<32).map { _ in try bytes.decode(UInt8.self) }
        }
        guard fields.allKeys.count == 7, try read("version", as: UInt8.self) == 1 else {
            throw DeviceAuthError.invalidChallenge
        }
        nonce = try bytes32("nonce")
        keyID = try bytes32("key_id")
        issuedAt = try read("issued_at", as: UInt64.self)
        expiresAt = try read("expires_at", as: UInt64.self)
        account = try read("account", as: String.self)
        audience = try read("audience", as: String.self)
        guard expiresAt >= issuedAt, expiresAt - issuedAt == 120,
              (1...255).contains(account.utf8.count), (1...255).contains(audience.utf8.count) else {
            throw DeviceAuthError.invalidChallenge
        }
    }

    var signingBytes: Data {
        var bytes = Data("PQC-Kit/device-auth\0".utf8)
        bytes.append(1)
        bytes.append(contentsOf: nonce)
        bytes.append(contentsOf: keyID)
        for timestamp in [issuedAt, expiresAt] {
            withUnsafeBytes(of: timestamp.bigEndian) { bytes.append(contentsOf: $0) }
        }
        for name in [account, audience] {
            bytes.append(UInt8(name.utf8.count))
            bytes.append(contentsOf: name.utf8)
        }
        return bytes
    }
}

private struct DeviceResponse: Encodable {
    let nonce: [UInt8]
    let signature: [UInt8]
}

extension DeviceChallenge {
    package static func validated(_ json: Data, account: String, audience: String) throws -> Self {
        guard let challenge = try? JSONDecoder().decode(Self.self, from: json) else {
            throw DeviceAuthError.invalidChallenge
        }
        // Swift String equality allows canonical equivalence. The protocol compares UTF-8 bytes.
        guard challenge.account.utf8.elementsEqual(account.utf8),
              challenge.audience.utf8.elementsEqual(audience.utf8) else {
            throw DeviceAuthError.contextMismatch
        }
        return challenge
    }

    package func response(using signer: Signer) throws -> Data {
        guard try signerKeyID(signer.publicKey).elementsEqual(keyID) else { throw DeviceAuthError.contextMismatch }
        let signature = try signer.sign(signingBytes)
        return try JSONEncoder().encode(DeviceResponse(nonce: nonce, signature: Array(signature)))
    }
}

extension Signer {
    /// Respond to a Rust v1 JSON challenge using account and audience from trusted local configuration.
    public func respond(to challengeJSON: Data, expectedAccount: String, expectedAudience: String) throws -> Data {
        let challenge = try DeviceChallenge.validated(challengeJSON, account: expectedAccount,
            audience: expectedAudience)
        return try challenge.response(using: self)
    }
}
