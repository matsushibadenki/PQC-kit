import Foundation
import PQCKit
import XCTest

final class ProfileTests: XCTestCase {
    func testEncryption() throws {
        let key = try Recipient()
        let restored = try Recipient(seed: key.exportSeed())
        for message in [Data(), Data([0, 255, 14])] {
            let envelope = try seal(message, to: key.publicKey)
            XCTAssertEqual(try restored.open(envelope), message)
            XCTAssertThrowsError(try Recipient().open(envelope))
            for offset in [0, 4, 5, 6, 38, 1158, 1170, envelope.count - 1] {
                var modified = envelope
                modified[offset] ^= 1
                XCTAssertThrowsError(try key.open(modified))
            }
            XCTAssertThrowsError(try key.open(envelope.dropLast()))
        }
        XCTAssertThrowsError(try Recipient(seed: Data(count: 31)))
    }

    func testSignatures() throws {
        let key = try Signer()
        let message = Data([0, 255])
        let signature = try Signer(seed: key.exportSeed()).sign(message)
        XCTAssertTrue(verify(signature, for: message, publicKey: key.publicKey))
        for offset in [4, 5, 6, 70] {
            var modified = signature
            modified[offset] ^= 1
            XCTAssertFalse(verify(modified, for: message, publicKey: key.publicKey))
        }
        XCTAssertFalse(verify(signature, for: Data(), publicKey: key.publicKey))
    }

    func testNodeExchange() throws {
        guard let path = ProcessInfo.processInfo.environment["PQC_TEST_EXCHANGE"] else {
            throw XCTSkip("Run node tests/interop.mjs to exchange messages with Node.js")
        }
        let dir = URL(fileURLWithPath: path)
        func read(_ name: String) throws -> Data {
            try Data(contentsOf: dir.appendingPathComponent(name))
        }
        let recipient = try Recipient(seed: read("recipient.seed"))
        let nodeMessage = try recipient.open(read("node.envelope"))
        XCTAssertEqual(nodeMessage, try read("message"))
        XCTAssertTrue(try verify(read("node.signature"), for: nodeMessage, publicKey: read("node.pub")))
        let keys = try VerifierKeyring(publicKeys: [read("node.pub")])
        XCTAssertTrue(try keys.verify(read("node.signature"), for: nodeMessage, keyID: read("node.id")))
        let restored = try Signer(seed: read("node.signer.seed"))
        XCTAssertEqual(restored.publicKey, try read("node.pub"))
        // Sign a distinct response and encrypt it to the reply recipient's public key.
        let reply = Data([1]) + nodeMessage
        let signer = try Signer()
        try signer.exportSeed().write(to: dir.appendingPathComponent("swift.signer.seed"))
        try signer.publicKey.write(to: dir.appendingPathComponent("swift.pub"))
        try signerKeyID(signer.publicKey).write(to: dir.appendingPathComponent("swift.id"))
        try signer.sign(reply).write(to: dir.appendingPathComponent("swift.signature"))
        try seal(reply, to: read("reply.recipient.pub")).write(to: dir.appendingPathComponent("swift.envelope"))
    }
}
