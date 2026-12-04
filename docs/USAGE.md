# Integration · 組み込み · 接入

Run shell commands from the repository root unless stated otherwise. Paths in dependency examples are relative to the consuming project.  
シェルコマンドは原則としてリポジトリのルートで実行します。依存先の相対パスは利用側のプロジェクトに合わせてください。  
除特别说明外，命令均在仓库根目录执行。依赖示例中的相对路径以使用方项目为基准。

## Swift

In Xcode, add the local package in `swift/` and link the `PQCKit` product. With SwiftPM, use the following package and target dependencies. Requires Swift tools 6.2+, macOS 26+ or iOS 26+.  
Xcodeで `swift/` をローカルパッケージとして追加し、対象ターゲットに `PQCKit` をリンクします。SwiftPMでは次の依存関係を指定します。  
在 Xcode 中添加 `swift/` 本地软件包，并将 `PQCKit` 链接到目标。使用 SwiftPM 时，分别添加以下软件包依赖和目标依赖。

```swift
.package(path: "../PQC/swift")
// target.dependencies
.product(name: "PQCKit", package: "swift")
```

```swift
import Foundation
import PQCKit

func roundTrip() throws {
    let recipient = try Recipient()
    let signer = try Signer()
    let message = Data("hello".utf8)
    let envelope = try seal(message, to: recipient.publicKey)
    let signature = try signer.sign(envelope)
    guard verify(signature, for: envelope, publicKey: signer.publicKey) else { return }
    let plaintext = try recipient.open(envelope)
    assert(plaintext == message)
}
```

## Rust

Install Cargo, a C toolchain and CMake. The repository was tested with Rust 1.99.1.  
Cargo、Cツールチェーン、CMakeを用意してください。Rust 1.99.1で検証しました。  
请安装 Cargo、C 工具链和 CMake。仓库已使用 Rust 1.99.1 验证。

```toml
[dependencies]
pqc-kit = { path = "../PQC/rust" }
```

```rust
use pqc_kit::{Error, Recipient, Signer, seal, verify};

fn main() -> Result<(), Error> {
    let recipient = Recipient::generate()?;
    let signer = Signer::generate()?;
    let envelope = seal(&recipient.public_key(), b"hello")?;
    let signature = signer.sign(&envelope)?;
    assert!(verify(&signer.public_key(), &envelope, &signature));
    assert_eq!(recipient.open(&envelope)?, b"hello");
    Ok(())
}
```

## Node.js

Build once for the target OS and CPU with the Rust prerequisites above. In the consuming app, install the built local directory. Node-API 8, Node.js 20+ and CommonJS or ESM are supported by the package interface. TypeScript consumers use the supplied declarations with their project's Node types. The methods are synchronous. Use a worker thread for latency-sensitive servers.  
配布先のOS・CPUごとにビルドし、利用側でビルド済みディレクトリをインストールします。TypeScriptではプロジェクトのNode型定義と同梱の型宣言を利用できます。暗号APIは同期処理なので、サーバーの応答遅延を避けたい場合はワーカースレッドで呼び出します。  
请针对目标系统和 CPU 编译，在使用方应用中安装编译后的本地目录。TypeScript 可使用项目中的 Node 类型和随附的类型声明。加密接口是同步的；对延迟敏感的服务可在工作线程中调用。

```sh
npm --prefix nodejs run build
# In the consuming app / 利用側アプリで / 在使用方项目中
npm install ../PQC/nodejs
```

```js
const { Recipient, Signer, seal, verify } = require('pqc-kit-native');
const recipient = Recipient.generate();
const signer = Signer.generate();
const envelope = seal(recipient.publicKey, Buffer.from('hello'));
const signature = signer.sign(envelope);
if (!verify(signer.publicKey, envelope, signature)) throw new Error('Invalid signature');
const plaintext = recipient.open(envelope);
```

## Tauri 2

Add the Rust dependency to the host's `src-tauri/Cargo.toml`. Install `@tauri-apps/api@2` and the local `tauri2/` package in the frontend.  
ホストの `src-tauri/Cargo.toml` に次のクレートを追加します。フロントエンドには `@tauri-apps/api@2` とローカルの `tauri2/` パッケージを追加します。  
将以下依赖添加到宿主的 `src-tauri/Cargo.toml`。在前端安装 `@tauri-apps/api@2` 和本地的 `tauri2/` 软件包。

```toml
[dependencies]
tauri-plugin-pqc-kit = { path = "../../PQC/tauri2" }
```

```rust
use std::sync::Arc;
use tauri_plugin_pqc_kit::{attach, Document, Recipient, Signer};

// In a real host, attach the document selected by the user.
#[tauri::command]
fn sample_document(webview: tauri::Webview) -> tauri::ResourceId {
    attach(&webview, Arc::new(Document::new(b"hello".to_vec())))
}

fn main() {
    let recipient = Recipient::generate().expect("recipient key");
    let signer = Signer::generate().expect("signing key");
    tauri::Builder::default()
        .plugin(tauri_plugin_pqc_kit::init(recipient, signer))
        .invoke_handler(tauri::generate_handler![sample_document])
        .run(tauri::generate_context!())
        .expect("Tauri host");
}
```

The sample generates session keys. For persistent identities, restore both seeds from protected storage at startup. Grant only the operations needed by each local webview. This example grants the full set to the trusted main window.  
この例の鍵はセッション限りです。同じ鍵を使い続ける場合は、起動時に保護された保管先からシードを復元します。下記は信頼済みのメイン画面ですべての操作を使うためのcapabilityです。各画面の用途に応じて権限を絞ってください。  
示例密钥仅用于本次会话。要保留身份，请在启动时从安全存储恢复种子。以下配置将全部操作授权给可信的主窗口，实际应用可按窗口用途缩小权限范围。

```json
{
  "identifier": "main-pqc",
  "windows": ["main"],
  "permissions": [
    "pqc-kit:allow-public-keys", "pqc-kit:allow-seal", "pqc-kit:allow-open",
    "pqc-kit:allow-sign", "pqc-kit:allow-verify", "core:resources:allow-close"
  ]
}
```

```js
import { invoke } from '@tauri-apps/api/core';
import { PQCDocument, publicKeys } from 'pqc-kit-tauri';

const keys = await publicKeys();
const docs = [];
try {
  const input = new PQCDocument(await invoke('sample_document'));
  docs.push(input);
  const sealed = await input.seal(keys.recipient);
  docs.push(sealed);
  const signature = await sealed.sign();
  if (!await sealed.verify(keys.signer, signature)) throw new Error('Invalid signature');
  const opened = await sealed.open();
  docs.push(opened);
  // A native host command can use document(&webview, opened.rid) to access the bytes.
} finally {
  await Promise.all(docs.map(doc => doc.close()));
}
```

## Key storage · 鍵の保管 · 密钥存储

Use `export_seed` / `exportSeed()` only to transfer a private key to protected storage. Restore it via Rust `from_seed`, Node.js `fromSeed`, or Swift `init(seed:)`. Store the purpose (recipient or signer) and profile version alongside it. Keep old recipient keys while their envelopes still need to be decrypted.  
秘密シードを保護された保管先へ書き出し、復元時は各言語のコンストラクタへ渡します。用途（受信鍵・署名鍵）とプロファイルの版も記録してください。鍵を更新した後も、過去の暗号文を開く間は古い受信鍵が必要です。  
将私钥种子导出到受保护的存储，再通过相应构造函数恢复。同时记录用途（接收或签名）和方案版本。轮换后，如仍需解密旧密文，请保留对应的旧接收密钥。

## Tests · テスト · 测试

```sh
cargo test --locked -p pqc-kit -p tauri-plugin-pqc-kit
npm --prefix nodejs run build
npm --prefix nodejs test
swift test --package-path swift
node tests/interop.mjs
```

Run the final two commands on macOS 26+ with Xcode 26+ installed. The final command runs Swift tests with freshly generated Node.js inputs and checks the returned artifacts in Node.js.  
最後の2コマンドにはmacOS 26以降とXcode 26以降が必要です。最後のコマンドは新しく生成したNode.jsのテスト入力をSwiftに渡し、Swiftから返った暗号文と署名をNode.jsで検証します。  
最后两条命令需要 macOS 26 及以上和 Xcode 26 及以上。最后一条命令用 Node.js 新生成的输入运行 Swift 测试，并在 Node.js 中验证 Swift 返回的密文和签名。

## Recipient rotation · 受信鍵の更新 · 接收密钥轮换

Restore the current and retained recipients from protected storage. Publish the keyring's current public key through the application's authenticated channel. On the next rotation construct a new keyring and keep each old recipient for as long as its envelopes must open. Removing a key from a ring affects that instance only. Seed storage and deletion remain under application control.

保護された保管先から現行の受信鍵と保管中の旧鍵を復元し、キーリングの公開鍵を本人確認済みの経路で配布します。次の更新時には新しいキーリングを作り、既存の暗号文を読む期間だけ該当の旧鍵を含めてください。キーリングから外しても、以前のインスタンスや保管先にある鍵は利用できます。

从安全存储恢复当前及保留的旧接收密钥，通过已验证身份的渠道发布密钥环的当前公钥。轮换时创建新密钥环，在旧密文仍需解密期间保留对应密钥。从新密钥环移除某个密钥仅影响该实例，应用仍需管理已保存的种子及旧实例。

```rust
let ring = pqc_kit::RecipientKeyring::new(current, [previous]);
let public_key = ring.public_key();
let plaintext = ring.open(&envelope)?;
```

```swift
let ring = RecipientKeyring(current: current, previous: [previous])
let publicKey = ring.publicKey
let plaintext = try ring.open(envelope)
```

```js
const { RecipientKeyring } = require('pqc-kit-native');
const ring = new RecipientKeyring(current, [previous]);
const publicKey = ring.publicKey;
const plaintext = ring.open(envelope);
```

```rust
// Tauri 2 · Host startup
let ring = tauri_plugin_pqc_kit::RecipientKeyring::new(current, [previous]);
let plugin = tauri_plugin_pqc_kit::init_with_keyring(ring, signer);
// tauri::Builder::default().plugin(plugin)
```

The existing Tauri guest API obtains the current public key via `publicKeys()` and opens retained documents via `doc.open()`. Unknown key IDs, malformed envelopes and authentication failures are rejected.  
Tauriの画面側では従来どおり `publicKeys()` で現行の公開鍵を取得し、`doc.open()` で復号します。未知の鍵ID、不正な形式、認証に失敗した暗号文は拒否されます。  
Tauri 前端通过现有的 `publicKeys()` 获取当前公钥，通过 `doc.open()` 解密。遇到未知密钥 ID、格式错误或认证失败时拒绝解密。
