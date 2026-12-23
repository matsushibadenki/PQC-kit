# PQC Kit

PQC Kit is a library for exchanging encrypted messages and verifying digital signatures between apps and servers written in different languages. It combines classical and post-quantum cryptography (PQC) and also supports challenge-response authentication for registered devices.

English · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

Encrypt a message for a recipient or verify who signed it from Swift, Android Java, Node.js, Rust, Tauri 2, C or C++. The packages use the same binary format. Encryption uses X-Wing (ML-KEM-768 and X25519), HKDF-SHA384 and AES-256-GCM. Verification requires both Ed25519 and ML-DSA-65 signatures.

A recipient keyring publishes the current public key and opens messages for retained keys after rotation.

For [device login](docs/LOGIN.md), start the Rust HTTP service and try the Node.js development CLI. The [Swift Keychain](docs/SWIFT-KEYCHAIN.md) and [Android Keystore](docs/ANDROID.md#device-login) clients request OS verification for each login. [C and C++ hosts](docs/C-CXX.md#login-approval) can supply their own approval callback and HTTP client.

## How the packages fit together

```mermaid
flowchart TD
    Swift["Swift · PQCKit"] --> Apple["Apple CryptoKit"]
    Node["Node.js<br/>Node-API"] --> Rust["Rust · pqc-kit"]
    Android["Android Java · JNI"] --> Rust
    Native["C / C++ · C ABI"] --> Rust
    App["Rust API"] --> Rust
    View["Tauri 2 WebView"] -->|"command + document handle"| Plugin["Rust plugin<br/>Documents and keys"]
    Plugin -->|"reply to calling WebView"| View
    Plugin --> Rust
    Apple --> Format["Profile 1<br/>Envelopes and detached signatures"]
    Rust --> Format
```

### Reopening a Tauri panel

```mermaid
sequenceDiagram
    participant A as Original peer
    participant R as Rust host
    participant B as Replacement peer
    A->>R: Open an envelope
    Note over A: Window closes
    Note over B: New WebView, same label
    Note over R: Complete the original IPC request
    B->>R: Sign with a fresh document handle
    R-->>B: Signature for this request
```

## Package integration

| Package | Integration |
| --- | --- |
| [Swift](swift/) | Add the local Swift package to an iOS 26+ or macOS 26+ target. CryptoKit handles all cryptography. |
| [Android Java](android/) | Add the arm64-v8a AAR as a file dependency. [Build, Java API and Keystore storage](docs/ANDROID.md) |
| [Node.js](nodejs/) | Install the archive for your OS and Node CPU architecture with npm. Includes TypeScript declarations. |
| [Rust](rust/) | Add `pqc-kit` as a Cargo path dependency. |
| [C and C++](c/) | Include `pqc_kit.h` and link to the shared library via CMake. [Build and API reference](docs/C-CXX.md) |
| [Tauri 2](tauri2/) | Register the Rust plugin and grant commands to selected webviews. The frontend works with document handles. |

To create a tested Node.js distribution from source, run the following from the repository root with the Rust and C build tools installed. Recipient applications need Node.js and npm. [Installation guide](docs/NODE-DISTRIBUTION.md)

```sh
npm --prefix nodejs run pack:native
```

The application authenticates public keys and protects exported private seeds. Anyone with the recipient’s public key can encrypt to it. Verify a detached signature when the sender’s identity matters. This initial protocol has not undergone independent security review.

[Integration examples](docs/USAGE.md) · [Android Java, Swift, Node.js and Rust device login](docs/DEVICE-AUTH.md) · [Profile and binary format](docs/DESIGN.md) · [Roadmap and validation](docs/ROADMAP.md) · [MIT license](LICENSE) · [Release criteria and conformance tests](docs/RELEASE-ASSURANCE.md)
