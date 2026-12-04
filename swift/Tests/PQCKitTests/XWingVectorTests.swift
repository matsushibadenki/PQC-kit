import CryptoKit
import Foundation
import XCTest

final class XWingVectorTests: XCTestCase {
    private struct Vector: Decodable {
        let seed, sk, pk, ct, ss: String
    }

    private func bytes(_ hex: String) throws -> Data {
        var digits = hex[...]
        var result = Data()
        while !digits.isEmpty {
            let pair = digits.prefix(2)
            XCTAssertEqual(pair.count, 2)
            result.append(try XCTUnwrap(UInt8(pair, radix: 16)))
            digits = digits.dropFirst(pair.count)
        }
        return result
    }

    func testXWingAppendixC() throws {
        let url = try XCTUnwrap(Bundle.module.url(forResource: "test-vectors", withExtension: "json", subdirectory: "XWing"))
        let vectors = try JSONDecoder().decode([Vector].self, from: Data(contentsOf: url))
        XCTAssertEqual(vectors.count, 3)
        for (index, vector) in vectors.enumerated() {
            let key = try XWingMLKEM768X25519.PrivateKey(seedRepresentation: bytes(vector.seed), publicKey: nil)
            XCTAssertEqual(key.seedRepresentation, try bytes(vector.sk), "sk \(index)")
            XCTAssertEqual(key.publicKey.rawRepresentation, try bytes(vector.pk), "pk \(index)")
            let recovered = try key.decapsulate(bytes(vector.ct))
            XCTAssertEqual(recovered.withUnsafeBytes { Data($0) }, try bytes(vector.ss), "ss \(index)")
        }
    }
}
