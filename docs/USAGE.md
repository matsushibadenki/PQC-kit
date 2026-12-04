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

For prebuilt archives, match the filename to the OS, Node CPU and Linux libc. Install in the consuming app with npm. For source development, the local directory workflow below is also available. [Archive installation and verification](NODE-DISTRIBUTION.md)

配布済みアーカイブを使う場合は、OS・Node.jsのCPU・Linuxのlibcに合うファイルを選び、利用側でnpmインストールします。ソース開発時は以下のローカルビルドも使えます。[配布物の導入と検証](NODE-DISTRIBUTION.md)

使用预编译归档时，请按系统、Node.js 的 CPU 架构及 Linux 的 libc 选择文件，并在使用方项目中通过 npm 安装。源码开发也可使用下方的本地目录方式。[归档安装与验证](NODE-DISTRIBUTION.md)

The Linux arm64 and x64 binaries built on Debian 12 require glibc symbols through 2.34. The verification matrix records the environments actually tested. [Tested targets](ROADMAP.md)

Debian 12で作成したLinux arm64・x64版はglibc 2.34のシンボルを使用します。検証した環境は[ロードマップ](ROADMAP.md)に記載しています。

在 Debian 12 上构建的 Linux arm64 和 x64 归档需要 glibc 2.34 的符号。已测试的环境见[路线图](ROADMAP.md)。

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
    "pqc-kit:allow-sign", "pqc-kit:allow-verify", "pqc-kit:allow-release"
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
  await Promise.all(docs.map(doc => doc.release()));
}
```

Call `release()` once for each document handle. The plugin removes that handle from the calling WebView. Another panel with its own handle to the same document can continue using it. Existing applications using the inherited `close()` can keep their `core:resources:allow-close` permission.

文書ハンドルごとに一度 `release()` を呼びます。呼び出し元のWebViewからそのハンドルが取り除かれ、同じ文書に別のハンドルを持つパネルは処理を続けられます。従来の `close()` を使うアプリでは、引き続き `core:resources:allow-close` 権限を使用できます。

每个文档句柄调用一次 `release()`。插件从调用方 WebView 移除该句柄，持有同一文档其他句柄的面板仍可使用文档。现有应用若继续调用继承的 `close()`，可保留 `core:resources:allow-close` 权限。

## Key storage · 鍵の保管 · 密钥存储

Use `export_seed` / `exportSeed()` only to transfer a private key to protected storage. Restore it via Rust `from_seed`, Node.js `fromSeed`, or Swift `init(seed:)`. Store the purpose (recipient or signer) and profile version alongside it. Keep old recipient keys while their envelopes still need to be decrypted.  
秘密シードを保護された保管先へ書き出し、復元時は各言語のコンストラクタへ渡します。用途（受信鍵・署名鍵）とプロファイルの版も記録してください。鍵を更新した後も、過去の暗号文を開く間は古い受信鍵が必要です。  
将私钥种子导出到受保护的存储，再通过相应构造函数恢复。同时记录用途（接收或签名）和方案版本。轮换后，如仍需解密旧密文，请保留对应的旧接收密钥。

## Tests · テスト · 测试

```sh
cargo test --locked -p pqc-kit -p tauri-plugin-pqc-kit
npm --prefix nodejs run build
npm --prefix nodejs test
node tests/profile1-reference.mjs swift/Tests/PQCKitTests/XWing/test-vectors.json
node tests/interop.mjs
```

The reference check needs OpenSSL 3.5+ on PATH. Run the exchange on macOS 26+ with Xcode 26+. It runs the full Swift test suite, then Node decrypts and verifies a distinct reply from Swift. For Swift-only development, use `swift test --package-path swift` (the Node exchange is skipped).

固定データの再現にはPATH上のOpenSSL 3.5以降が必要です。双方向テストはmacOS 26以降・Xcode 26以降で実行します。Swiftの全テストを実行した後、Node.jsが往路とは異なる返信を復号し、Swiftの署名を検証します。Swift単体で開発する場合は `swift test --package-path swift` で実行でき、Node.jsとの交換はスキップされます。

复现固定数据需要 PATH 中的 OpenSSL 3.5 或更高版本。在 macOS 26 及以上并安装 Xcode 26 及以上的环境中运行双向测试。运行全部 Swift 测试后，Node.js 解密内容与请求不同的回复，并验证 Swift 的签名。单独开发 Swift 时可运行 `swift test --package-path swift`，此时会跳过与 Node.js 的交换。

### Tauri panel isolation · パネル間の文書分離 · 面板间文档隔离

The desktop test gives both WebViews the same PQC permissions. A panel can use and release its own handle to a shared document. All five document commands reject the other panel’s handle with `unknown document`.

The test closes `peer` while its plaintext and envelope handles are still live. It waits for Tauri’s `Destroyed` event, then recreates the panel with the same label and configuration. The new WebView must reject both old handles and accept a newly attached document. The surviving `main` panel verifies the same signature with its original handle both while `peer` is closed and after it reopens.

デスクトップテストでは両方のWebViewに同じPQC権限を付与します。各パネルは明示的に共有された文書を自分のハンドルで操作・解放でき、別パネルのハンドルを使った5つの文書操作はすべて `unknown document` で拒否されます。

平文と暗号文のハンドルが有効な状態で `peer` を閉じます。Tauriの `Destroyed` 通知を待って同じラベル・設定で再作成し、新しいWebViewが両方の旧ハンドルを拒否すること、新しく付与したハンドルを使えることを確認します。開いたままの `main` は、相手が閉じている間と再作成後の両方で、元のハンドルを使って同じ署名を検証します。

桌面测试为两个 WebView 授予相同的 PQC 权限。每个面板都可以用自己的句柄操作和释放显式共享的文档。使用另一面板的句柄执行五种文档操作时，均须返回 `unknown document`。

测试在明文和密文句柄仍然有效时关闭 `peer`，等待 Tauri 发出 `Destroyed` 事件，再使用相同的标签和配置重建面板。新的 WebView 必须拒绝两个旧句柄，并能使用新授予的文档句柄。始终打开的 `main` 面板在对方面板关闭期间及重建后，都用原句柄验证同一个签名。

The in-flight test uses the real `PQCDocument.open()` command. The test host pauses its Rust task after the first poll, closes the panel and resumes the task after the replacement starts observing IPC callbacks. It waits for the original responder to return a document handle and for a JavaScript round trip on the replacement. The replacement must observe its own reply, neither callback of the old request, and no entry for the old result in its resource table.

処理中のテストでは実際の `PQCDocument.open()` を使います。テストホストはRustが復号タスクを最初に実行したところでタスクを一時停止し、パネルを閉じます。新しいWebViewがIPCコールバックの観測を始めてから処理を再開し、元の応答処理の完了と新しい画面でのJavaScriptの往復を待ちます。新しい画面が自分宛ての応答を受け取り、旧要求の成功・失敗コールバックを受け取らず、旧結果の文書ハンドルも持たないことを確かめます。

测试通过真实的 `PQCDocument.open()` 发起解密。在 Rust 首次轮询该任务后，测试宿主暂停任务并关闭面板。新 WebView 开始观察 IPC 回调后，宿主恢复任务，等待原应答完成以及新视图中的一次 JavaScript 往返。新视图必须收到自己的应答，原请求的成功和失败回调均不得触发，旧结果的文档句柄也不得出现在新视图的资源表中。

**macOS · WKWebView**

```sh
npm --prefix tests/tauri-webview ci --no-audit --no-fund
npm --prefix tests/tauri-webview run build
node tests/tauri-webview/run-host.mjs
```

### Linux Tauri WebView

```sh
bash tests/tauri-webview/run-linux.sh
```

Run on Linux with Rust, Node.js/npm, CMake, WebKitGTK 4.1 development files, D-Bus, Xvfb and xauth. The test builds a local Tauri app and loads the package’s JavaScript API in WebKitGTK. It checks signatures on a decrypted document and on plaintext recovered from an archived Profile 1 envelope, then releases the handles and checks that each one is rejected. A successful run prints `PQC WebView checks passed`.

LinuxでRust、Node.js・npm、CMake、WebKitGTK 4.1の開発パッケージ、D-Bus、Xvfb、xauthを用意して実行します。テスト用のTauriアプリが実際のWebKitGTKでパッケージのJavaScript APIを読み込みます。新旧の受信鍵で復号した文書の署名と、解放した各ハンドルが拒否されることを確認します。成功時は `PQC WebView checks passed` と表示します。

在 Linux 上安装 Rust、Node.js/npm、CMake、WebKitGTK 4.1 开发包、D-Bus、Xvfb 和 xauth 后运行。测试用 Tauri 应用在真实 WebKitGTK 中加载软件包的 JavaScript API，验证用新旧接收密钥解密所得文档的签名，随后释放所有句柄并确认它们无法再使用。成功时输出 `PQC WebView checks passed`。

[Linux dependencies and CI · Linux依存関係とCI · Linux 依赖和 CI](../.github/workflows/linux-webview.yml)

### Windows x64 · Tauri WebView2

```cmd
.\tests\tauri-webview\run-windows.cmd
```

Run from the repository root on a Windows x64 desktop with the x64 MSVC Rust toolchain, Visual Studio C++ Build Tools and Windows SDK, CMake, Node.js/npm and the Evergreen WebView2 Runtime. The launcher runs the same JavaScript checks as Linux. After compilation, the host has 90 seconds to finish. Success requires both exit code 0 and the guest’s completion line `PQC WebView checks passed`.

Windows x64で、x64 MSVC版Rust、Visual StudioのC++ビルドツールとWindows SDK、CMake、Node.js・npm、Evergreen WebView2 Runtimeを用意し、リポジトリのルートで実行します。Linuxと同じJavaScriptテストが走ります。ビルド後の制限時間は90秒で、終了コード0と、ゲストの完了を示す `PQC WebView checks passed` の両方を確認します。

在 Windows x64 桌面安装 x64 MSVC 版 Rust、Visual Studio C++ 生成工具和 Windows SDK、CMake、Node.js/npm 以及 Evergreen WebView2 Runtime，然后在仓库根目录运行。启动脚本执行与 Linux 相同的 JavaScript 测试。编译完成后限时 90 秒，退出码为 0 且收到前端完成标记 `PQC WebView checks passed` 才算通过。

[Windows CI](../.github/workflows/windows-webview.yml) · [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/#windows) · [WebView2 Runtime](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)

### macOS CI

**macOS crypto interoperability** runs on relevant pull requests, changes to `main`, manual dispatch and Mondays at 03:23 UTC. The weekly run picks up changes to the hosted image’s default Xcode, SDK and CryptoKit runtime. The job logs their versions, reproduces all seven fixtures, and tests Rust, Node.js and Swift. Check the version step when comparing results between runs.

**macOS crypto interoperability** は対象ファイルのプルリクエストと `main` への変更、手動実行、毎週月曜12時23分（日本時間）に動作します。週次実行でランナーの標準Xcode・SDK・CryptoKitランタイムの更新も検知できます。各実行ではOSとツールの版を記録し、固定データ7件を再現してRust・Node.js・Swiftを検証します。結果が変わった場合は実行ログのバージョン情報を比較してください。

**macOS crypto interoperability** 会在相关拉取请求、`main` 上的相关更改、手动触发及每周一北京时间11时23分运行。即使仓库没有更新，每周运行也能覆盖托管环境默认 Xcode、SDK 和 CryptoKit 运行时的变动。作业记录系统与工具版本，复现七个固定文件，并测试 Rust、Node.js 和 Swift。比较不同运行的结果时，可查阅版本记录。

[Workflow · ワークフロー · 工作流](../.github/workflows/macos-interop.yml)

### iOS 26 Simulator

```sh
python3 tests/ios-simulator.py
```

On a Mac with Xcode and an available iOS 26 iPhone simulator, this command runs the four Swift regression tests on the oldest and newest installed iOS 26 runtimes with an available iPhone. A single eligible runtime runs once. The command reads each Xcode result bundle to check the device, OS and passing test names for encryption, signatures, archived Profile 1 decryption after key rotation, and the three X-Wing vectors. Use `--results-dir PATH` to keep the bundles in a new subdirectory on each run. The macOS exchange test runs separately.

Xcodeと利用可能なiOS 26のiPhoneシミュレータがあるMacで実行します。対象となる最古・最新のランタイムでSwiftの4テストを実行し、対象が1版なら1回だけ実行します。Xcodeの結果から端末・OS・各テストの合格を照合します。対象は暗号化、署名、鍵更新後のProfile 1固定暗号文の復号、X-Wingの既知解3組です。`--results-dir PATH` を付けると実行ごとのサブディレクトリに結果を保存できます。Node.jsとの双方向交換はmacOSで実行します。

在安装了 Xcode 且有可用 iOS 26 iPhone 模拟器的 Mac 上运行。命令在符合条件的最早和最新运行时上执行四项 Swift 测试，只有一个版本时运行一次。它从 Xcode 结果包核对设备、系统版本和各项通过记录，覆盖加密、签名、密钥轮换后的 Profile 1 历史密文解密以及三组 X-Wing 已知答案。使用 `--results-dir PATH` 可将每次运行的结果保存在独立子目录中。与 Node.js 的双向交换在 macOS 上单独运行。

**iOS 26 crypto regression** runs on relevant pull requests and pushes to `main`, on manual dispatch, and on Mondays at 03:37 UTC. Failed runs retain available result bundles for seven days.

**iOS 26 crypto regression** は対象ファイルのプルリクエストと `main` への変更、手動実行、毎週月曜12時37分（日本時間）に動作します。失敗時に生成済みの結果バンドルを7日間保存します。

**iOS 26 crypto regression** 在相关拉取请求、向 `main` 推送相关改动、手动触发和每周一北京时间11时37分运行。若运行失败，已生成的结果包保留七天。

[Workflow · ワークフロー · 工作流](../.github/workflows/ios-simulator.yml)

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
