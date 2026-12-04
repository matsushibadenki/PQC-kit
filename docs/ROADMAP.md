# Roadmap · ロードマップ · 路线图

| Status | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| 🟢 [Done] | Hybrid encryption and two-part signatures across four packages | 4つのパッケージでハイブリッド暗号化と二重署名を実装 | 四个软件包均已实现混合加密和双重签名 |
| 🟢 [Done] | Bidirectional Swift ↔ Node.js/Rust interoperability on macOS, including binary messages | macOSでSwiftとNode.js／Rustの暗号文・署名を双方向に交換して検証 | 在 macOS 上双向验证 Swift 与 Node.js／Rust 生成的密文及签名 |
| 🟢 [Done] | Reject altered headers, payloads, signatures and incorrect keys | ヘッダー・本文・署名の改変と鍵の取り違えをテスト | 测试篡改标头、正文、签名及使用错误密钥的情况 |
| 🟢 [Done] | Tauri mock-runtime IPC round trip and per-webview document access | Tauriの模擬ランタイムでIPC往復とWebView間のハンドル分離を確認 | 在 Tauri 模拟运行时验证 IPC 往返及不同 WebView 的句柄隔离 |
| 🟢 [Done] | Four tests on iOS 26.2 Simulator (iPhone 17 Pro) covering encryption, signatures, frozen Profile 1 with rotation, and the X-Wing vectors | iOS 26.2のiPhone 17 Proシミュレータで暗号化、署名、固定Profile 1と鍵更新、X-Wing既知解の4テストに合格 | 在 iOS 26.2 的 iPhone 17 Pro 模拟器上通过加密、签名、固定 Profile 1 与密钥轮换、X-Wing 已知答案四项测试 |
| 🟢 [Done] | Frozen Profile 1 envelopes, keys and signatures checked against an independent generator | 独立生成した鍵・暗号文・署名を固定し、3言語で互換性を検証 | 使用独立生成器冻结密钥、密文和签名，并通过三种语言验证 |
| 🟢 [Done] | Recipient key rotation across Swift, Rust, Node.js and Tauri, including archived envelopes | 4環境で受信鍵の更新と旧暗号文の復号に対応 | 四个环境均支持接收密钥轮换及历史密文解密 |
| 🟢 [Done] | Target-specific Node archives verified by offline npm install in a fresh consumer project | OS・CPU別のNodeアーカイブを新規プロジェクトへオフライン導入し、固定暗号文と署名を検証 | 将针对系统与 CPU 的 Node 归档离线安装到全新项目，验证固定密文和签名 |
| 🟢 [Done] | Implement native packaging CI with independent Node 20 and 24 consumer jobs and archive digest verification | ネイティブ向けCIを実装し、ビルドと別のジョブでSHA-256照合とNode 20・24の導入テストを行う構成を追加 | 实现原生打包 CI，在独立作业中校验归档摘要并测试 Node 20 和 24 的安装 |
| 🟢 [Done] | Matched all three Appendix C vectors across drafts 06–11 and tested CryptoKit and RustCrypto against them | 草案06〜11の付録C全3組を照合し、CryptoKitとRustCryptoで既知解に合格 | 比对草案 06 至 11 附录 C 的全部三组样例，并用 CryptoKit 和 RustCrypto 验证 |
| 🟢 [Done] | Implement macOS CI for both providers’ KEM vectors, fixture reproduction and bidirectional exchange with separate request and reply keys | macOS CIに両実装の既知解、固定データの再現、往復で受信鍵を分けた双方向テストを実装 | 实现 macOS CI，验证两种实现的已知答案、复现固定数据，并用不同的收件密钥测试请求与回复 |
| 🟢 [Done] | Implement iOS simulator CI and validate all four required cases locally on iOS 26.2 and 26.5 | iOSシミュレータCIを実装し、26.2・26.5の両方で暗号化・署名・旧暗号文の復号・X-Wing既知解を確認 | 实现 iOS 模拟器 CI，并在本地 iOS 26.2 和 26.5 上验证加密、签名、历史密文解密和 X-Wing 已知答案 |
| 🟢 [Done] | Tauri 2 guest API tested on Debian 12 arm64 with WebKitGTK 2.50.6, including archived envelopes and document-only release | Debian 12 arm64のWebKitGTK 2.50.6でTauri 2のJavaScript API、旧暗号文の復号、PQC文書に限定したハンドル解放を検証 | 在 Debian 12 arm64 的 WebKitGTK 2.50.6 上验证 Tauri 2 的 JavaScript API、历史密文解密和专用于 PQC 文档的句柄释放 |
| 🟢 [Done] | Add a Windows x64 MSVC launcher and CI workflow for the shared Tauri WebView document tests | Tauriの共通文書テストにWindows x64 MSVC用の起動スクリプトとWebView2用CIを追加 | 为 Tauri 共用文档测试添加 Windows x64 MSVC 启动脚本和 WebView2 CI 工作流 |
| 🟢 [Done] | Shared launcher and document tests passed on macOS arm64 with WebKit 22625.2.8.11.9 | macOS arm64のWebKit 22625.2.8.11.9で共通ランチャーと文書テストに合格 | 在 macOS arm64 的 WebKit 22625.2.8.11.9 上通过共用启动脚本和文档测试 |
| 🟢 [Done] | Implement release-candidate CI linking the commit, five archive digests, ten consumer checks and four platform suites | リリース候補CIに、コミット、5配布物のSHA-256、10件の導入テスト、4つの統合テストをまとめる機能を実装 | 实现候选版本 CI，关联提交、五个归档的 SHA-256、十项安装测试和四组平台集成测试 |
| 🟢 [Done] | Verified all five document operations reject a foreign handle in two live WebViews on macOS (WKWebView) and Debian 12 (WebKitGTK 2.50.6). Releasing an explicitly shared handle preserves the owner's access | macOSのWKWebViewとDebian 12のWebKitGTK 2.50.6で各2画面を起動し、別画面のハンドルを使った5操作の拒否と、明示的に共有したハンドルの解放後も所有元が操作できることを確認 | 在 macOS 的 WKWebView 和 Debian 12 的 WebKitGTK 2.50.6 各开启两个视图，验证五种文档操作均拒绝另一视图的句柄，且释放显式共享的句柄后所有者仍可操作 |
| 🟢 [Done] | Verified on macOS WKWebView and Debian 12 WebKitGTK 2.50.6 that recreating a panel with the same label invalidates its old plaintext and envelope handles while the surviving panel retains access | macOSのWKWebViewとDebian 12のWebKitGTK 2.50.6で、パネルを同じラベルで再作成すると平文・暗号文の旧ハンドルが失効し、開いたままのパネルは元のハンドルを引き続き使えることを確認 | 在 macOS WKWebView 和 Debian 12 WebKitGTK 2.50.6 上验证同标签重建面板后，旧明文和密文句柄均失效，始终打开的面板仍可使用原句柄 |
| 🟢 [Done] | On macOS WKWebView, a successful in-flight decryption completed after same-label panel replacement. Its callbacks and result handle stayed out of the new view | macOSのWKWebViewで処理中の復号を同ラベルのパネル再作成後に完了させ、旧要求のコールバックと結果ハンドルが新しい画面に渡らないことを確認 | 在 macOS WKWebView 上让进行中的解密在同标签面板重建后完成，确认旧请求的回调和结果句柄均未进入新视图 |
| 🟠 [Next] | Exercise the late error response from a failed decryption across panel replacement | 復号が失敗した場合も、旧要求のエラー応答が再作成した画面に届かないことを検証 | 验证解密失败时，旧请求迟到的错误应答也不会送达重建后的视图 |
| 🔴 [Later] | Allocate a new suite ID if a reviewed revision changes the wire format | レビュー済みの改訂で形式が変わる場合は新しい方式IDを割り当てる | 经审查的修订如改变线格式，则分配新的方案标识符 |
| ⭕️ [Pending] | First hosted release-candidate record and first hosted runs of Windows x64 WebView2 CI, Linux WebView CI, iOS simulator CI, macOS interoperability CI, Windows x64 MSVC packaging and the full packaging matrix | 初回のリリース候補記録の生成、Windows x64 WebView2・Linux WebView・iOSシミュレータ・macOS互換性の各CI、Windows x64 MSVCビルド、全ターゲットのパッケージ検証をGitHub上で初回実行 | 在 GitHub 托管环境首次生成候选版本记录并运行 Windows x64 WebView2 测试、Linux WebView 测试、iOS 模拟器测试、macOS 互操作测试、Windows x64 MSVC 构建和完整打包矩阵 |
| ⭕️ [Pending] | Independent protocol review before the stable release | 安定版に向けた第三者によるプロトコルレビュー | 稳定发布前进行独立协议审查 |
| ⭕️ [Pending] | Physical iOS devices and native Windows desktop integration | iOS実機での動作確認とWindowsネイティブ環境でのデスクトップ統合確認 | 在 iOS 真机上验证，并检查原生 Windows 桌面集成 |

Local validation · 検証環境 · 验证环境 — Apple Silicon, macOS 27.2.1, Swift 6.4.2, Xcode 27.2, Node.js 26.13.0, Rust 1.99.1. [Reproduce / 再実行 / 复现](USAGE.md#tests--テスト--测试)

[X-Wing revision comparison · X-Wing改訂比較 · X-Wing 草案对比](XWING-REVISIONS.md)

## Node.js packages · 配布物の検証 · 归档验证

| npm target | Runtime · 実行環境 · 运行环境 | Checks · 確認内容 · 验证项 |
| --- | --- | --- |
| `darwin-arm64` | Apple Silicon, Node.js 26.13.0 / 22.17.1 | CommonJS, ESM, Profile 1, key rotation |
| `darwin-x64` | Rosetta 2, Node.js 20.19.5 | CommonJS, ESM, Profile 1, key rotation |
| `linux-arm64-glibc` | Debian 12 arm64 container, Node.js 20.19.5 | CommonJS, ESM, Profile 1, key rotation, Debian slim offline install |
| `linux-x64-glibc` | Debian 12 amd64 container under emulation, Node.js 20.19.5 | CommonJS, ESM, Profile 1, key rotation |

On macOS arm64, npm rejected the x64 archive with `EBADPLATFORM`. A TypeScript 5.9.3 consumer compiled with strict NodeNext resolution and ran against the installed arm64 archive.

macOS arm64では、x64版の導入時にnpmが `EBADPLATFORM` を返しました。TypeScript 5.9.3の利用例も、strict・NodeNextでコンパイルし、導入済みのarm64版で実行しました。

在 macOS arm64 上，npm 以 `EBADPLATFORM` 拒绝安装 x64 归档。TypeScript 5.9.3 示例已在 strict 和 NodeNext 模式下编译，并使用安装后的 arm64 归档运行。

[Build and install · 作成と導入 · 构建与安装](NODE-DISTRIBUTION.md)

The workflow passed actionlint 1.7.12 locally. On Apple Silicon, one archive produced with Node 22.17.1 passed the build digest check and offline installation in a separate working directory using Node 20.19.5 and 24.11.1. Hosted-runner results are tracked separately above.

ワークフローはactionlint 1.7.12で検査済みです。Apple SiliconではNode 22.17.1で作成した同一のアーカイブを別の作業ディレクトリに渡し、Node 20.19.5・24.11.1の両方でビルド時のダイジェスト照合とオフライン導入に合格しました。ホスト型ランナーでの確認状況は上表に記載しています。

工作流已通过 actionlint 1.7.12 静态检查。在 Apple Silicon 上，将 Node 22.17.1 构建的同一归档交给独立工作目录，使用 Node 20.19.5 和 24.11.1 均通过构建摘要校验和离线安装。托管运行器的验证进度见上表。
