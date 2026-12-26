# Release assurance · リリースの検証 · 发布验证

## Stable release criteria · 安定版の条件 · 稳定版条件

Maintain a release candidate until all three conditions are met for the intended release revision.

安定版として公開するリビジョンについて、次の3条件を満たすまではリリース候補として扱います。

在拟发布的修订满足以下三项条件之前，维持候选版本状态。

| Evidence | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| Candidate | Retain the verification record, checksums and tested artifacts for the release commit. Include conformance outcomes and list the OS, CPU and runtime versions that were exercised. Label simulator and physical-device results explicitly. | リリース対象コミットの検証記録、チェックサム、試験済み成果物を保管します。適合性の結果と、検証したOS・CPU・ランタイムを記録し、シミュレータと実機を明示します。 | 保留发布提交的验证记录、摘要及已测试的制品。记录兼容性结果及所测系统、CPU 和运行时版本，明确区分模拟器与真机结果。 |
| Independent review | Obtain an independent security review covering the topics below. Publish the review scope, reviewed revision, summary of findings, fix references and retest outcomes. Resolve and independently retest all high and critical findings before stable release. Coordinate disclosure of any remaining findings. | 下表の範囲について独立したセキュリティレビューを受けます。範囲・対象リビジョン・指摘の概要・修正箇所・再確認結果を公開します。重大度が高または緊急の指摘は安定版公開前に解消し、独立した再確認を受けます。残る指摘は公開手順を調整します。 | 对下表所列范围进行独立安全审查。公布审查范围、修订、发现摘要、修复引用及复测结果。发布稳定版前解决所有高危和严重问题并独立复测。协调其余发现的披露。 |
| Platform claims | For platforms advertised with OS-backed approval or key recovery, verify approval, cancellation and recovery on the supported device configurations. | OSの本人確認や鍵の復元をサポート対象として案内する環境では、対応する実機構成で承認・取消・復元を検証します。 | 对声明支持系统验证或密钥恢复的平台，在受支持的真机配置上验证批准、取消与恢复。 |

The independent review is pending. The hosted workflow verifies release candidates. Maintainers check the three conditions before publishing a stable release. [Candidate verification](NODE-DISTRIBUTION.md#release-candidates--リリース候補の照合--候选版本校验)

独立レビューは未実施です。CIはリリース候補を検証し、安定版の公開前にはメンテナーが上の3条件を確認します。

独立审查尚待完成。CI 验证候选版本，由维护者在发布稳定版前核对以上三项条件。

## Review scope · レビュー対象 · 审查范围

| Area | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| Profile 1 | Review the secure use of the existing KEM, KDF, authenticated encryption and dual-signature APIs, including header authentication and binding the two public keys and exact message bytes. [Design](DESIGN.md) | 既存のKEM・KDF・認証付き暗号・二重署名APIの使い方を確認します。ヘッダーの認証、両公開鍵と正確なメッセージバイト列の結び付けを含みます。 | 审查现有 KEM、KDF、认证加密及双签名 API 的安全用法，包括标头认证及两把公钥和消息字节的绑定。 |
| Trust and key lifecycle | Check enrollment, authenticated public-key distribution, rotation and revocation, including archived documents and permissions that outlive a request. [Usage](USAGE.md) | 登録、公開鍵の本人性確認、鍵更新・失効を確認します。保存済み文書と要求終了後も残る権限も対象です。 | 检查登记、公钥可信分发、轮换及撤销，并涵盖历史文档和请求结束后仍有效的权限。 |
| Login and delivery | Check challenge expiry, replay prevention, token handling, transaction boundaries and error paths. [Login](LOGIN-SECURITY.md) · [Delivery](AUTHENTICATED-MESSAGES.md) | チャレンジの期限、再送防止、トークン管理、トランザクション境界、失敗時の処理を確認します。 | 检查挑战有效期、防重放、令牌管理、事务边界及错误处理。 |
| Parsers and FFI | Check length and identifier handling, buffer ownership, and how long seed copies remain live after success, errors and cancellation. [C/C++ API](C-CXX.md) | 長さ・識別子の処理、バッファの所有権、成功・失敗・取消時にシードのコピーが残る期間を確認します。 | 检查长度和标识符处理、缓冲区所有权，以及成功、出错与取消后种子副本的生命周期。 |

## Shared Profile 1 conformance · 共通適合性テスト · 共用兼容性测试

```sh
node tests/profile1-conformance.mjs
```

Run at the repository root with Node.js 20+, Cargo and the C toolchain, and macOS 26+ with a compatible Swift toolchain for Swift. Append `rust`, `node` or `swift` to run selected implementations. The command checks the seven fixture hashes, exercises the selected implementations, and writes a JSON report to stdout on success. The report records the commit, whether the working tree was clean, the corpus digest, the host and the tested implementations. macOS CI publishes the same report.

リポジトリのルートで、Node.js 20以降・Cargo・Cツールチェーンを使って実行します。SwiftにはmacOS 26以降と対応するSwiftツールチェーンが必要です。`rust`、`node`、`swift` を指定すると対象を選べます。7つの固定データのハッシュを照合し、成功時にコミット、作業ツリーの状態、コーパスのダイジェスト、実行環境、実装ごとの結果をJSONで出力します。macOS CIもこの記録を公開します。

在仓库根目录使用 Node.js 20+、Cargo 及 C 工具链执行。Swift 需要 macOS 26+ 及兼容的 Swift 工具链。可通过 `rust`、`node` 或 `swift` 选择实现。命令校验七份固定数据的摘要，成功后输出 JSON，包含提交、工作区状态、语料库摘要、主机环境和各实现的结果。macOS CI 同样发布该记录。

### Installed consumers · インストール済みの利用側 · 已安装的使用方

The release candidate record contains the exact passed case IDs under `conformance.consumers` for Android Java (API 35 x86_64 emulator with the ARM64 native bridge), Tauri (WKWebView, WebKitGTK and WebView2), and C and C++ (macOS arm64 and Windows x64 MSVC). Android compares the installed APK's bytes and its included JNI library with the release build. Tauri packs the JavaScript dependency during installation and checks the published plugin interface through a real WebView. The C and C++ tests link to the installed macOS library or the downloaded Windows SDK. The record checks each target's commit, corpus digest, package digest and passed case IDs.

リリース候補記録の `conformance.consumers` に、Android Java（API 35のx86_64エミュレータとARM64ネイティブブリッジ）、Tauri（WKWebView・WebKitGTK・WebView2）、C・C++（macOS arm64・Windows x64 MSVC）の合格ケースIDを記録します。Androidではインストール済みAPKと同梱のJNIライブラリをリリースビルドと照合します。TauriではJS依存をパックしてインストールし、実際のWebViewから公開プラグインAPIを呼びます。C・C++ではインストール済みのmacOSライブラリまたは取得したWindows SDKにリンクします。記録の集約時にコミット、コーパスと配布物のハッシュ、合格ケースIDを各環境で照合します。

候选版本记录在 `conformance.consumers` 中保留精确的通过用例 ID，涵盖 Android Java（API 35 x86_64 模拟器与 ARM64 原生桥接）、Tauri（WKWebView、WebKitGTK、WebView2）以及 C 和 C++（macOS arm64、Windows x64 MSVC）。Android 核对已安装的 APK 和内含 JNI 库与发行构建一致。Tauri 安装打包的 JavaScript 依赖，在实际 WebView 中调用插件公开接口。C/C++ 测试链接已安装的 macOS 库或下载的 Windows SDK。汇总时逐个核对提交、语料库与制品摘要及通过的用例 ID。

### Corpus v1 · コーパスv1 · 语料库 v1

Each case starts from the original fixtures and applies one mutation. Open uses `recipient.seed` and `envelope.bin`. A successful open must return `plaintext.bin` byte for byte. Verify uses `signer.pub`, `envelope.bin` as the message, and `signature.bin`. A rejection means no plaintext or a failed verification. The fixture seeds are public test data. [Manifest and fixtures](../swift/Tests/PQCKitTests/Profile1/) · [Wire format](DESIGN.md#binary-format--バイナリ形式--二进制格式)

各ケースは元の固定データから始め、変更を1つ適用します。復号に `recipient.seed` と `envelope.bin` を使い、成功時は `plaintext.bin` とバイト単位で照合します。検証には `signer.pub`、署名対象の `envelope.bin`、`signature.bin` を使います。拒否時は平文を返さず、署名検証は失敗します。シードは公開済みのテストデータです。

每个用例都从原始固定数据开始并应用一项修改。解密使用 `recipient.seed` 和 `envelope.bin`，成功时逐字节比对 `plaintext.bin`。验签使用 `signer.pub`、作为消息的 `envelope.bin` 和 `signature.bin`。拒绝时无明文输出或验签失败。种子为公开测试数据。

| Mutation | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| `original` | Use the fixture verbatim | 固定データをそのまま使う | 使用原始固定数据 |
| `flip` | XOR the input byte at zero-based offset `at` with 1 | 入力の0始まりの位置 `at` のバイトを1とXOR | 将输入中从0计数的 `at` 处字节与1异或 |
| `truncate` | Keep the first `at` bytes of the input | 入力の先頭 `at` バイトを残す | 保留输入的前 `at` 个字节 |
| `appendZero` | Append one zero byte to the input | 入力の末尾に0を1バイト追加 | 在输入末尾追加一个零字节 |
| `flipMessage` | XOR the message byte at offset `at` with 1 during verification | 検証時にメッセージの位置 `at` のバイトを1とXOR | 验签时将消息中 `at` 处字节与1异或 |
| `truncateKey` | Keep the first `at` bytes of the signing public key during verification | 検証時に署名公開鍵の先頭 `at` バイトを残す | 验签时保留签名公钥的前 `at` 个字节 |
