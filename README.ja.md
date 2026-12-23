# PQC Kit

PQC Kitは、異なる言語で作られたアプリとサーバーの間で、暗号化したメッセージを交換し、電子署名を検証するためのライブラリです。従来の暗号と耐量子計算機暗号（PQC）を組み合わせ、登録済み端末のチャレンジ・レスポンス認証にも利用できます。

[English](README.md) · 日本語 · [简体中文](README.zh-CN.md)

Swiftで暗号化したメッセージをNode.jsで復号したり、Rustで署名したデータをiOSで検証したりできます。Android向けJava、C・C++を含む各パッケージは共通のバイナリ形式を使います。暗号化にはX-Wing（ML-KEM-768とX25519）、HKDF-SHA384、AES-256-GCMを使用します。署名の検証にはEd25519とML-DSA-65の両方の成功が必要です。

受信鍵を更新するときは、キーリングから現行の公開鍵を配布し、保管した旧鍵で過去の暗号文も開けます。

[端末ログイン](docs/LOGIN.md)は、RustのHTTPサービスと開発用のNode.js CLIで試せます。[SwiftのKeychain](docs/SWIFT-KEYCHAIN.md)と[AndroidのKeystore](docs/ANDROID.md#device-login)を使うクライアントは、ログインごとにOSで本人確認します。[C・C++](docs/C-CXX.md#login-approval)では、アプリ側で承認コールバックとHTTP通信を実装します。

## パッケージの仕組み

```mermaid
flowchart TD
    Swift["Swift · PQCKit"] --> Apple["Apple CryptoKit"]
    Node["Node.js<br/>Node-API"] --> Rust["Rust · pqc-kit"]
    Android["Android Java · JNI"] --> Rust
    Native["C / C++ · C ABI"] --> Rust
    App["Rust API"] --> Rust
    View["Tauri 2 WebView"] -->|"コマンドと文書ハンドル"| Plugin["Rust プラグイン<br/>文書と鍵を保持"]
    Plugin -->|"呼び出し元への応答"| View
    Plugin --> Rust
    Apple --> Format["Profile 1<br/>暗号文と分離署名"]
    Rust --> Format
```

### Tauriのパネルを開き直したとき

```mermaid
sequenceDiagram
    participant A as 元のパネル
    participant R as Rustホスト
    participant B as 再作成したパネル
    A->>R: 暗号文の復号を要求
    Note over A: ウインドウを閉じる
    Note over B: 同じラベルの新しいWebView
    Note over R: 元のIPC要求への応答を完了
    B->>R: 新しい文書ハンドルで署名を要求
    R-->>B: この要求に対する署名
```

## パッケージの導入

| パッケージ | 導入方法 |
| --- | --- |
| [Swift](swift/) | iOS 26以降・macOS 26以降のターゲットにローカルSwiftパッケージを追加します。暗号処理はCryptoKitが担当します。 |
| [Android Java](android/) | arm64-v8a向けAARをファイル依存関係に追加します。[ビルド手順・Java API・Keystore保管](docs/ANDROID.md) |
| [Node.js](nodejs/) | OSとNode.jsのCPUに合うアーカイブをnpmで導入します。TypeScriptの型定義を同梱しています。 |
| [Rust](rust/) | Cargoのパス依存関係に `pqc-kit` を追加します。 |
| [C・C++](c/) | `pqc_kit.h` をインクルードし、CMakeで共有ライブラリにリンクします。[ビルド手順とAPI](docs/C-CXX.md) |
| [Tauri 2](tauri2/) | Rustプラグインを登録し、対象のWebViewにコマンドの権限を付与します。文書はRustに保持し、画面側からはハンドルで操作します。 |

配布用アーカイブを作るには、Rust・Cのビルド環境でルートから次のコマンドを実行します。利用側はNode.jsとnpmで導入できます。[インストール手順](docs/NODE-DISTRIBUTION.md)

```sh
npm --prefix nodejs run pack:native
```

公開鍵と本人の対応付け、秘密シードの保管は利用側が担当します。受信者の公開鍵を知っていれば誰でも暗号文を作れるため、送信者を確認する用途には署名検証も使います。初版のプロトコルは第三者によるセキュリティ監査を受けていません。

[組み込み例](docs/USAGE.md) · [Android Java・Swift・Node.js・Rustのデバイス認証](docs/DEVICE-AUTH.md) · [設計とバイナリ形式](docs/DESIGN.md) · [ロードマップと検証状況](docs/ROADMAP.md) · [MITライセンス](LICENSE) · [安定版の条件と適合性テスト](docs/RELEASE-ASSURANCE.md)
