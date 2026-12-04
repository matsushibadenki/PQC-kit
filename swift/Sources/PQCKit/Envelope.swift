import CryptoKit
import Foundation

public enum PQCError: Error {
    case invalidKey, invalidEnvelope
}

private let envelopePrefix = Data([0x50, 0x51, 0x43, 0x45, 1, 1])
private let keyIDEnd = envelopePrefix.count + 32
private let kemEnd = keyIDEnd + 1120
private let headerLength = kemEnd + 12

private func contentKey(_ secret: SymmetricKey, header: Data) -> SymmetricKey {
    HKDF<SHA384>.deriveKey(inputKeyMaterial: secret, salt: header,
                           info: Data("PQC-Kit/envelope/key".utf8), outputByteCount: 32)
}

private func envelopeKeyID(_ envelope: Data) throws -> Data {
    guard envelope.count >= headerLength + 16, envelope.starts(with: envelopePrefix) else {
        throw PQCError.invalidEnvelope
    }
    return Data(envelope.dropFirst(envelopePrefix.count).prefix(32))
}

public struct RecipientKeyring: Sendable {
    private let current: Recipient
    private let previous: [Data: Recipient]

    public init(current: Recipient, previous: [Recipient] = []) {
        self.current = current
        self.previous = Dictionary(previous.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
    }

    public var publicKey: Data { current.publicKey }

    public func open(_ envelope: Data) throws -> Data {
        let id = try envelopeKeyID(envelope)
        guard let key = id == current.id ? current : previous[id] else { throw PQCError.invalidEnvelope }
        return try key.openBody(envelope)
    }
}

public struct Recipient: Sendable {
    private let key: XWingMLKEM768X25519.PrivateKey

    fileprivate let id: Data

    private init(key: XWingMLKEM768X25519.PrivateKey) {
        self.key = key
        id = Data(SHA256.hash(data: key.publicKey.rawRepresentation))
    }

    public init() throws { try self.init(key: .generate()) }

    public init(seed: Data) throws {
        guard seed.count == 32 else { throw PQCError.invalidKey }
        try self.init(key: .init(seedRepresentation: seed, publicKey: nil))
    }

    public var publicKey: Data { key.publicKey.rawRepresentation }
    public func exportSeed() -> Data { key.seedRepresentation }

    public func open(_ envelope: Data) throws -> Data {
        guard try envelopeKeyID(envelope) == id else { throw PQCError.invalidEnvelope }
        return try openBody(envelope)
    }

    fileprivate func openBody(_ envelope: Data) throws -> Data {
        let header = Data(envelope.prefix(headerLength))
        do {
            let secret = try key.decapsulate(header[keyIDEnd..<kemEnd])
            let box = try AES.GCM.SealedBox(nonce: .init(data: header.suffix(12)),
                                             ciphertext: envelope.dropFirst(headerLength).dropLast(16),
                                             tag: envelope.suffix(16))
            return try AES.GCM.open(box, using: contentKey(secret, header: header), authenticating: header)
        } catch {
            throw PQCError.invalidEnvelope
        }
    }
}

/// Encrypt a message for the owner of an authenticated X-Wing public key.
public func seal(_ message: Data, to publicKey: Data) throws -> Data {
    guard publicKey.count == 1216 else { throw PQCError.invalidKey }
    let recipient = try XWingMLKEM768X25519.PublicKey(rawRepresentation: publicKey)
    let encapsulation = try recipient.encapsulate()
    let nonce = AES.GCM.Nonce()
    var header = envelopePrefix
    header.append(contentsOf: SHA256.hash(data: publicKey))
    header.append(encapsulation.encapsulated)
    nonce.withUnsafeBytes { header.append(contentsOf: $0) }
    let box = try AES.GCM.seal(message, using: contentKey(encapsulation.sharedSecret, header: header),
                               nonce: nonce, authenticating: header)
    return header + box.ciphertext + box.tag
}
