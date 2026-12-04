import Foundation
import PQCKit
import XCTest

final class DeviceAuthTests: XCTestCase {
    private func challenge(for signer: Signer) throws -> [String: Any] {
        [
            "version": 1, "nonce": Array(0..<32), "key_id": Array(try signerKeyID(signer.publicKey)),
            "issued_at": 10, "expires_at": 130, "account": "café", "audience": "認証.example"
        ]
    }

    func testBindsIdentityByUTF8AndKeyID() throws {
        let signer = try Signer()
        let fields = try challenge(for: signer)
        let json = try JSONSerialization.data(withJSONObject: fields)
        for (account, audience) in [("cafe\u{301}", "認証.example"), ("café", "other.example")] {
            XCTAssertThrowsError(try signer.respond(to: json, expectedAccount: account, expectedAudience: audience)) {
                XCTAssertEqual($0 as? DeviceAuthError, .contextMismatch)
            }
        }
        XCTAssertThrowsError(try Signer().respond(to: json, expectedAccount: "café", expectedAudience: "認証.example")) {
            XCTAssertEqual($0 as? DeviceAuthError, .contextMismatch)
        }
        let response = try signer.respond(to: json, expectedAccount: "café", expectedAudience: "認証.example")
        let wire = try XCTUnwrap(JSONSerialization.jsonObject(with: response) as? [String: Any])
        XCTAssertEqual(Set(wire.keys), ["nonce", "signature"])
        XCTAssertEqual(wire["nonce"] as? [Int], Array(0..<32))
        XCTAssertEqual((wire["signature"] as? [UInt8])?.count, 3379)
    }

    func testRejectsMalformedChallenges() throws {
        let signer = try Signer()
        let original = try challenge(for: signer)
        let edits: [(String, Any)] = [
            ("version", 2), ("nonce", [0]), ("nonce", "AA=="), ("key_id", Array(repeating: 256, count: 32)),
            ("issued_at", -1), ("expires_at", 9), ("expires_at", 131), ("issued_at", UInt64.max),
            ("account", ""), ("audience", String(repeating: "é", count: 128)), ("unexpected", true)
        ]
        for (field, value) in edits {
            var changed = original
            changed[field] = value
            let json = try JSONSerialization.data(withJSONObject: changed)
            XCTAssertThrowsError(try signer.respond(to: json, expectedAccount: "café", expectedAudience: "認証.example")) {
                XCTAssertEqual($0 as? DeviceAuthError, .invalidChallenge, field)
            }
        }
    }

    func testRustExchange() throws {
        guard let path = ProcessInfo.processInfo.environment["PQC_DEVICE_AUTH_EXCHANGE"] else {
            throw XCTSkip("Run the Rust swift_client_exchange integration test to supply challenges")
        }
        let dir = URL(fileURLWithPath: path, isDirectory: true)
        let seed = try XCTUnwrap(Bundle.module.url(forResource: "signer.seed", withExtension: nil, subdirectory: "Profile1"))
        let signer = try Signer(seed: Data(contentsOf: seed))
        for name in ["frozen", "live"] {
            let input = try Data(contentsOf: dir.appendingPathComponent(name + ".challenge"))
            let response = try signer.respond(to: input, expectedAccount: "device-鍵", expectedAudience: "files.example")
            try response.write(to: dir.appendingPathComponent(name + ".response"))
        }
    }
}
