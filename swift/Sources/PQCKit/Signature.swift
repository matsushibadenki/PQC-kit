import CryptoKit
import Foundation

private let signaturePrefix = Data([0x50, 0x51, 0x43, 0x53, 1, 1])
private let signerPublicKeyLength = 32 + 1952

/// Full SHA-256 digest of a Profile 1 signing public key, for key lookup.
public func signerKeyID(_ publicKey: Data) throws -> Data {
    guard publicKey.count == signerPublicKeyLength else { throw PQCError.invalidKey }
    return Data(SHA256.hash(data: publicKey))
}

/// A snapshot of the signing public keys trusted for one identity or policy.
public struct VerifierKeyring: Sendable {
    private let keys: [Data: Data]

    public init(publicKeys: [Data]) throws {
        var trusted: [Data: Data] = [:]
        for key in publicKeys { trusted[try signerKeyID(key)] = key }
        keys = trusted
    }

    public func verify(_ signature: Data, for message: Data, keyID: Data) -> Bool {
        guard keyID.count == 32, let key = keys[keyID] else { return false }
        return PQCKit.verify(signature, for: message, publicKey: key)
    }
}

private func transcript(publicKey: Data, message: Data) -> Data {
    signaturePrefix + Data(SHA256.hash(data: publicKey)) + message
}

public struct Signer: Sendable {
    private let ed: Curve25519.Signing.PrivateKey
    private let pq: MLDSA65.PrivateKey

    public init() throws {
        ed = .init()
        pq = try .init()
    }

    public init(seed: Data) throws {
        guard seed.count == 64 else { throw PQCError.invalidKey }
        ed = try .init(rawRepresentation: seed.prefix(32))
        pq = try .init(seedRepresentation: seed.suffix(32), publicKey: nil)
    }

    public var publicKey: Data { ed.publicKey.rawRepresentation + pq.publicKey.rawRepresentation }
    public func exportSeed() -> Data { ed.rawRepresentation + pq.seedRepresentation }

    public func sign(_ message: Data) throws -> Data {
        let data = transcript(publicKey: publicKey, message: message)
        return try signaturePrefix + ed.signature(for: data) + pq.signature(for: data)
    }
}

public func verify(_ signature: Data, for message: Data, publicKey: Data) -> Bool {
    guard publicKey.count == signerPublicKeyLength, signature.count == signaturePrefix.count + 64 + 3309,
          signature.starts(with: signaturePrefix),
          let ed = try? Curve25519.Signing.PublicKey(rawRepresentation: publicKey.prefix(32)),
          let pq = try? MLDSA65.PublicKey(rawRepresentation: publicKey.suffix(1952)) else { return false }
    let data = transcript(publicKey: publicKey, message: message)
    return ed.isValidSignature(signature.dropFirst(signaturePrefix.count).prefix(64), for: data)
        && pq.isValidSignature(signature.suffix(3309), for: data)
}
