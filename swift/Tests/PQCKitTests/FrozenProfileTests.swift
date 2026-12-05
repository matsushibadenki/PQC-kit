import Foundation
import PQCKit
import XCTest

final class FrozenProfileTests: XCTestCase {
    func testFrozenProfileAndRecipientRotation() throws {
        func fixture(_ name: String) throws -> Data {
            let url = try XCTUnwrap(Bundle.module.url(forResource: name, withExtension: nil, subdirectory: "Profile1"))
            return try Data(contentsOf: url)
        }
        let old = try Recipient(seed: fixture("recipient.seed"))
        let signer = try Signer(seed: fixture("signer.seed"))
        let envelope = try fixture("envelope.bin")
        let message = try fixture("plaintext.bin")
        XCTAssertEqual(old.publicKey, try fixture("recipient.pub"))
        XCTAssertEqual(signer.publicKey, try fixture("signer.pub"))
        XCTAssertTrue(try verify(fixture("signature.bin"), for: envelope, publicKey: signer.publicKey))
        let id = try signerKeyID(signer.publicKey)
        XCTAssertEqual(id.map { String(format: "%02x", $0) }.joined(),
                       "8cd10c2cc5ca933652c2d40496887e0f5d58901a65b0cdbaf2f73663488f1284")
        let next = try Signer()
        let keys = try VerifierKeyring(publicKeys: [next.publicKey, signer.publicKey])
        let signature = try fixture("signature.bin")
        XCTAssertTrue(keys.verify(signature, for: envelope, keyID: id))
        XCTAssertFalse(try keys.verify(signature, for: envelope, keyID: signerKeyID(next.publicKey)))
        XCTAssertFalse(keys.verify(signature, for: envelope, keyID: id.prefix(8)))
        XCTAssertFalse(try VerifierKeyring(publicKeys: [next.publicKey]).verify(signature, for: envelope, keyID: id))
        XCTAssertThrowsError(try VerifierKeyring(publicKeys: [id]))
        XCTAssertEqual(try old.open(envelope), message)

        let current = try Recipient()
        let ring = RecipientKeyring(current: current, previous: [old, old])
        let unsupportedURL = try XCTUnwrap(Bundle.module.url(forResource: "unsupported-suite", withExtension: "bin", subdirectory: "XWing"))
        let unsupported = try Data(contentsOf: unsupportedURL)
        XCTAssertThrowsError(try old.open(unsupported))
        XCTAssertThrowsError(try ring.open(unsupported))
        XCTAssertEqual(ring.publicKey, current.publicKey)
        // Data sliced from a larger transport frame can have a nonzero startIndex.
        let framed = Data([0xaa, 0xbb]) + envelope
        XCTAssertEqual(try ring.open(framed.dropFirst(2)), message)
        let fresh = try seal(message, to: ring.publicKey)
        XCTAssertEqual(try ring.open(fresh), message)
        XCTAssertThrowsError(try RecipientKeyring(current: current).open(envelope))
        var relabeled = envelope
        relabeled.replaceSubrange(6..<38, with: fresh[6..<38])
        XCTAssertThrowsError(try ring.open(relabeled))
        XCTAssertThrowsError(try ring.open(envelope.prefix(38)))
    }
}
