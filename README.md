# PQC Kit

English · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

Encrypt a message for a recipient or verify who signed it from Swift, Node.js, Rust or Tauri 2. All four packages use the same binary format. Encryption uses X-Wing (ML-KEM-768 and X25519), HKDF-SHA384 and AES-256-GCM. Verification requires both Ed25519 and ML-DSA-65 signatures.

A recipient keyring publishes the current public key and opens messages for retained keys after rotation.

| Package | Integration |
| --- | --- |
| [Swift](swift/) | Add the local Swift package to an iOS 26+ or macOS 26+ target. CryptoKit handles all cryptography. |
| [Node.js](nodejs/) | Build the Node-API addon locally, then import the package from JavaScript or TypeScript. |
| [Rust](rust/) | Add `pqc-kit` as a Cargo path dependency. |
| [Tauri 2](tauri2/) | Register the Rust plugin and grant commands to selected webviews. The frontend works with document handles. |

From the repository root, try the Node.js package with a Rust toolchain, C compiler and CMake installed.

```sh
npm --prefix nodejs run build
npm --prefix nodejs test
```

The application authenticates public keys and protects exported private seeds. Anyone with the recipient’s public key can encrypt to it. Verify a detached signature when the sender’s identity matters. This initial protocol has not undergone independent security review.

[Integration examples](docs/USAGE.md) · [Profile and binary format](docs/DESIGN.md) · [Roadmap and validation](docs/ROADMAP.md) · [MIT license](LICENSE)
