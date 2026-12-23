import Foundation
import PQCKit
import XCTest

final class ProfileConformanceTests: XCTestCase {
    private struct Corpus: Decodable {
        let schemaVersion: Int
        let profile: Int
        let cases: [Case]
    }

    private struct Case: Decodable {
        enum Operation: String, Decodable { case open, verify }
        enum Expected: String, Decodable { case plaintext, valid, reject }
        enum Mutation: String, Decodable {
            case original, flip, truncate, appendZero, flipMessage, truncateKey
        }
        let id: String
        let operation: Operation
        let expected: Expected
        let mutation: Mutation
        let at: Int?
    }

    func testSharedProfile1Conformance() throws {
        func fixture(_ name: String) throws -> Data {
            let url = try XCTUnwrap(Bundle.module.url(forResource: name, withExtension: nil, subdirectory: "Profile1"))
            return try Data(contentsOf: url)
        }

        let corpus = try JSONDecoder().decode(Corpus.self, from: fixture("conformance-v1.json"))
        XCTAssertEqual(corpus.schemaVersion, 1)
        XCTAssertEqual(corpus.profile, 1)
        XCTAssertFalse(corpus.cases.isEmpty)
        let recipient = try Recipient(seed: fixture("recipient.seed"))
        let plaintext = try fixture("plaintext.bin")
        let envelope = try fixture("envelope.bin")
        let signature = try fixture("signature.bin")
        let publicKey = try fixture("signer.pub")
        for item in corpus.cases {
            var input = item.operation == .open ? envelope : signature
            var message = envelope
            var key = publicKey
            switch item.mutation {
            case .original: break
            case .flip: input[try XCTUnwrap(item.at)] ^= 1
            case .truncate: input = Data(input.prefix(try XCTUnwrap(item.at)))
            case .appendZero: input.append(0)
            case .flipMessage: message[try XCTUnwrap(item.at)] ^= 1
            case .truncateKey: key = Data(key.prefix(try XCTUnwrap(item.at)))
            }
            switch (item.operation, item.expected) {
            case (.open, .plaintext):
                XCTAssertEqual(try recipient.open(input), plaintext, item.id)
            case (.open, .reject):
                XCTAssertThrowsError(try recipient.open(input), item.id) { error in
                    guard case PQCError.invalidEnvelope = error else {
                        return XCTFail("\(item.id): \(error)")
                    }
                }
            case (.verify, .valid), (.verify, .reject):
                XCTAssertEqual(verify(input, for: message, publicKey: key), item.expected == .valid, item.id)
            default:
                XCTFail("Invalid expected outcome for \(item.id)")
            }
        }
    }
}
