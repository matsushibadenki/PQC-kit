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
        XCTAssertEqual(try old.open(envelope), message)

        let current = try Recipient()
        let ring = RecipientKeyring(current: current, previous: [old, old])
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
