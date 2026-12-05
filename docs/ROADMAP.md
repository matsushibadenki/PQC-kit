# Roadmap · ロードマップ · 路线图

| Status | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| 🟢 [Done] | Hybrid encryption and two-part signatures across five packages | 5つのパッケージでハイブリッド暗号化と二重署名を実装 | 五个软件包均已实现混合加密和双重签名 |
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
| 🟢 [Done] | Implement release-candidate CI linking the commit, five archive digests, ten consumer checks and four platform suites, plus the required PostgreSQL inbox recovery check | リリース候補CIにコミット、5配布物のSHA-256、10件の導入テスト、4環境のテスト、PostgreSQL受信箱の復旧結果を記録。すべての成功を必須化 | 候选版本 CI 汇总提交、五个归档的 SHA-256、十项安装测试、四组平台测试以及 PostgreSQL 收件箱恢复测试，全部通过才生成记录 |
| 🟢 [Done] | Verified all five document operations reject a foreign handle in two live WebViews on macOS (WKWebView) and Debian 12 (WebKitGTK 2.50.6). Releasing an explicitly shared handle preserves the owner's access | macOSのWKWebViewとDebian 12のWebKitGTK 2.50.6で各2画面を起動し、別画面のハンドルを使った5操作の拒否と、明示的に共有したハンドルの解放後も所有元が操作できることを確認 | 在 macOS 的 WKWebView 和 Debian 12 的 WebKitGTK 2.50.6 各开启两个视图，验证五种文档操作均拒绝另一视图的句柄，且释放显式共享的句柄后所有者仍可操作 |
| 🟢 [Done] | Verified on macOS WKWebView and Debian 12 WebKitGTK 2.50.6 that recreating a panel with the same label invalidates its old plaintext and envelope handles while the surviving panel retains access | macOSのWKWebViewとDebian 12のWebKitGTK 2.50.6で、パネルを同じラベルで再作成すると平文・暗号文の旧ハンドルが失効し、開いたままのパネルは元のハンドルを引き続き使えることを確認 | 在 macOS WKWebView 和 Debian 12 WebKitGTK 2.50.6 上验证同标签重建面板后，旧明文和密文句柄均失效，始终打开的面板仍可使用原句柄 |
| 🟢 [Done] | On macOS WKWebView and Debian 12 WebKitGTK 2.50.6 (three runs each), a successful in-flight decryption completed after same-label panel replacement. Its callbacks and result handle stayed out of the new view | macOSのWKWebViewとDebian 12のWebKitGTK 2.50.6で各3回、処理中の復号を同ラベルのパネル再作成後に完了させ、旧要求のコールバックと結果ハンドルが新しい画面に渡らないことを確認 | 在 macOS WKWebView 和 Debian 12 WebKitGTK 2.50.6 上各验证三次，让进行中的解密在同标签面板重建后完成，确认旧请求的回调和结果句柄均未进入新视图 |
| 🟢 [Done] | On macOS WKWebView and Debian 12 WebKitGTK 2.50.6 (three runs each), the replacement received its own decryption error and neither callback from the original panel’s failed decryption | macOSのWKWebViewとDebian 12のWebKitGTK 2.50.6で各3回、同じラベルで開き直した画面が自身の復号エラーを受け取り、認証に失敗した旧要求のコールバックは届かないことを確認 | 在 macOS WKWebView 和 Debian 12 WebKitGTK 2.50.6 上各验证三次，同标签重建的视图收到自身的解密错误，旧面板认证失败的请求未触发新视图中的任何回调 |
| 🔴 [Later] | Allocate a new suite ID if a reviewed revision changes the wire format | レビュー済みの改訂で形式が変わる場合は新しい方式IDを割り当てる | 经审查的修订如改变线格式，则分配新的方案标识符 |
| ⭕️ [Pending] | First hosted release-candidate record and first hosted runs of Windows x64 WebView2 CI, Linux WebView CI, iOS simulator CI, macOS interoperability CI, Windows x64 MSVC packaging and the full packaging matrix | 初回のリリース候補記録の生成、Windows x64 WebView2・Linux WebView・iOSシミュレータ・macOS互換性の各CI、Windows x64 MSVCビルド、全ターゲットのパッケージ検証をGitHub上で初回実行 | 在 GitHub 托管环境首次生成候选版本记录并运行 Windows x64 WebView2 测试、Linux WebView 测试、iOS 模拟器测试、macOS 互操作测试、Windows x64 MSVC 构建和完整打包矩阵 |
| ⭕️ [Pending] | Independent protocol review before the stable release | 安定版に向けた第三者によるプロトコルレビュー | 稳定发布前进行独立协议审查 |
| ⭕️ [Pending] | Physical iOS devices and native Windows desktop integration | iOS実機での動作確認とWindowsネイティブ環境でのデスクトップ統合確認 | 在 iOS 真机上验证，并检查原生 Windows 桌面集成 |

Local validation · 検証環境 · 验证环境 — Apple Silicon, macOS 27.2.1, Swift 6.4.2, Xcode 27.2, Node.js 26.13.0, Rust 1.99.1. [Reproduce / 再実行 / 复现](USAGE.md#tests--テスト--测试)

[X-Wing revision comparison · X-Wing改訂比較 · X-Wing 草案对比](XWING-REVISIONS.md)

## Android Java support · Android向けJava対応 · Android Java 支持

| Status | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| 🟢 [Done] | The Java sample installs the arm64-v8a release AAR. On an API 36 emulator it matched both Profile 1 public keys, opened the frozen envelope, verified the signature and rejected tampering. Rust decrypted and verified a fresh Android reply. | arm64-v8aのリリースAARをJavaサンプルに組み込み、API 36エミュレータでProfile 1の両公開鍵の一致、固定暗号文の復号、署名検証、改変時の拒否を確認。Androidで生成した新しい暗号文と署名もRustで復号・検証。 | Java 示例引入了 arm64-v8a 发行版 AAR。在 API 36 模拟器上比对了 Profile 1 的两种公钥，解密固定密文、验证签名并拒绝篡改。Rust 成功解密并验证了 Android 新生成的应答。 |
| 🟢 [Done] | On an API 36 arm64 emulator, the Java client signed the v1 fixture and rejected mismatched accounts, audiences and signing keys. Rust accepted a fresh response once in the issuing login and rejected a different login and a replay. | API 36のarm64エミュレータでJavaがv1固定チャレンジに署名し、アカウント・対象サービス・署名鍵の不一致を拒否。Rustは新規応答を発行元のログインで1回だけ受理し、別のログインへの提出と再送を拒否。 | 在 API 36 arm64 模拟器上，Java 客户端签署了 v1 固定挑战，并拒绝账户、受众或签名密钥不匹配的请求。Rust 仅在签发挑战的登录会话中接受一次新应答，并拒绝跨会话提交和重放。 |
| 🟢 [Done] | On an API 36 arm64 emulator, the Java client restored its Keystore-protected signing seed after a force-stop and answered a fresh Rust login challenge. An altered GCM tag and a deleted wrapping key each prevented signing. | API 36のarm64エミュレータでアプリの強制停止後にKeystoreで保護した署名シードを復元し、Rustの新規チャレンジで認証。GCMタグの改変時と保護鍵の削除時は署名前に拒否。 | 在 API 36 arm64 模拟器上强制停止应用后，Java 客户端恢复了由 Keystore 保护的签名种子，并通过了 Rust 的新登录挑战。篡改 GCM 标签或删除保护密钥均会阻止签名。 |
| 🟢 [Done] | On an API 36 arm64 emulator, removing one signer deleted its wrapping key and ciphertext. After an injected file cleanup failure and app restart, the removed signer could no longer sign, retry completed cleanup, and Rust accepted a login with the other signer. | API 36のarm64エミュレータで署名鍵を個別削除。ファイル削除を失敗させてアプリを再起動し、対象鍵での署名拒否、再試行による削除完了、別の登録鍵によるRust認証の成功を確認。 | 在 API 36 arm64 模拟器上验证了单独删除签名密钥。注入文件清理故障并重启应用后，目标密钥无法签名，重试成功清理剩余文件，另一已登记密钥仍通过 Rust 登录验证。 |
| 🟢 [Done] | Android CI builds the release AAR and both Java consumer APKs on changes to their inputs. A clean local build passed the packaged JNI and seven fixture checks. | Android・Rustなどの入力変更時にリリースAAR、JavaサンプルAPK、テストAPKをビルドするCIを追加。開発環境でクリーンビルドし、同梱JNIと固定データ7件の検査に合格。 | Android CI 会在构建输入变更时生成发行版 AAR、Java 示例 APK 和测试 APK。本地从零构建通过了 JNI 库及七个固定测试文件的检查。 |
| ⭕️ [Pending] | Confirm the first hosted Ubuntu build and download the AAR artifact from that run. | GitHubのUbuntuランナーでの初回実行と、その実行からのAAR取得を確認する。 | 验证 GitHub 托管 Ubuntu 环境的首次构建，并从该次运行下载 AAR。 |
| 🟢 [Done] | Release candidates require the Android build. The record job retrieves its AAR by artifact ID, rechecks its SHA-256 and records it alongside five Node checksums. A local run with the built AAR accepted an earlier build attempt and rejected a one-byte change. | リリース候補でAndroidビルドの成功を必須化。成果物IDで取得したAARのSHA-256を再照合し、Nodeの5件とともに記録。開発環境で実際のAARを使い、前の試行のビルドを受理し、1バイトの変更を拒否することを確認。 | 候选版本要求 Android 构建成功。记录任务按制品 ID 获取 AAR，重新核对 SHA-256，并与五个 Node 校验和一同记录。本地使用实际构建的 AAR，验证了可接受先前构建尝试的产物，并拒绝改动一个字节的文件。 |
| 🟠 [Next] | Run the Java consumer with R8 enabled on an arm64 emulator and verify that JNI calls through the release AAR survive shrinking. | R8を有効にしたJava利用アプリをarm64エミュレータで実行し、コード縮小後もリリースAARのJNIを呼び出せることを検証する。 | 在 arm64 模拟器上运行启用 R8 的 Java 示例，验证代码压缩后仍可调用发行版 AAR 的 JNI 接口。 |

[Android Java integration · Android向けJavaの導入手順 · Android Java 接入指南](ANDROID.md)

## Device and client authentication · デバイス・クライアント認証 · 设备与客户端认证

| Status | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| 🟢 [Done] | Select an enrolled signing key by its full SHA-256 ID with `VerifierKeyring`. Rust, Swift and Node.js verify Profile 1 signatures, and Tauri exposes the Rust API to its host. | `VerifierKeyring` で登録済みの署名鍵をSHA-256の完全なIDで選択。Rust・Swift・Node.jsでProfile 1署名を検証でき、TauriのRustホストでも利用可能。 | `VerifierKeyring` 按完整 SHA-256 标识选择已登记的签名公钥。Rust、Swift 和 Node.js 可验证配置方案 1 签名，Tauri 的 Rust 宿主可直接使用。 |
| 🟢 [Done] | Rust device challenge–response prototype with wire vectors. Expired responses, wrong audiences and removed keys are rejected. Of 16 simultaneous submissions, exactly one succeeds. | Rustで登録済みデバイス認証を試作し、固定ベクターを公開。期限切れ・対象サービス違い・登録解除した鍵を拒否し、同じ応答の16件同時送信では1件のみ成功することを検証。 | Rust 已实现已登记设备的挑战应答原型并提供固定向量。验证了拒绝过期、受众不匹配和已移除的密钥，16 次并发提交同一应答仅成功一次。 |
| 🟢 [Done] | Bind a Rust device challenge to the issuing login session. Submissions from another session preserve the challenge. Among 16 concurrent submissions across two sessions, only one from the issuer succeeds. | Rustデバイス認証を発行元のログインセッションに結び付け、別セッションからの提出では未消費のまま拒否。2セッションからの16件同時提出で発行元の1件だけが成功。 | Rust 设备挑战可绑定至签发时的登录会话。其他会话提交时拒绝且保留挑战。两个会话共 16 次并发提交，仅原会话的一次成功。 |
| 🟢 [Done] | End a Rust device login across all its clones. Verified rejection during signature verification, isolation of other logins and recovery of all 1,024 pending slots. | Rustのデバイス認証でログイン終了を複製にも反映。署名検証中の終了による拒否、他のログインの継続、未消費1,024件分の枠の回収を確認。 | Rust 设备登录结束后所有副本同时失效。已验证并发验证时取消会拒绝应答、其他登录可继续，以及回收全部 1,024 个待验证名额。 |
| 🟢 [Done] | Rust authentication hosts share enrolled keys, login sessions and one-time challenges in PostgreSQL. Two Docker hosts with distinct IPs raced three times on PostgreSQL 17. Exactly one accepted each response. Both rejected ended logins, and re-enrollment did not revive revoked challenges. | Rustの認証ホスト間で登録鍵・ログイン状態・チャレンジ消費をPostgreSQLで共有。異なるIPのDockerホスト2台とPostgreSQL 17で3回競合させ、毎回1件だけ受理。終了済みログインは両方が拒否し、鍵の再登録後も旧応答は失効。 | Rust 认证主机通过 PostgreSQL 共享已登记密钥、登录状态和挑战消费记录。两台不同 IP 的 Docker 主机在 PostgreSQL 17 上竞争三次，每次仅接受一份应答。两台均拒绝已结束的登录，重新登记密钥也未恢复已失效的挑战。 |
| 🟢 [Done] | Shared login attempts expire after five minutes on the PostgreSQL clock. Verified issuer shutdown, rejection on both hosts after signature checks, isolation of active logins and migration of sessions without a deadline. | 共有ログイン試行はPostgreSQL時刻で5分後に失効。発行ホスト停止時の拒否、署名検証後に期限を越えた2台での拒否、他のログインの継続、期限のない旧セッションの移行を確認。 | 共享登录尝试按 PostgreSQL 时钟在五分钟后过期。已验证签发主机停机、两台主机验签后遇到会话过期均拒绝应答、其他登录继续有效，以及无期限旧会话的迁移。 |
| 🟢 [Done] | PostgreSQL maintenance reclaims up to 255 expired sessions per call across accounts. While one host was held inside a deletion, a second completed an unrelated login and reclaimed two sessions. Login requests now reclaim up to 32 sessions and recover challenge capacity even with a larger backlog. | PostgreSQLでアカウントを横断し、期限切れセッションを1回最大255件回収。1台が削除中に待機している間も、別ホストは他アカウントの認証と2件の回収を完了。通常のログイン処理での回収は最大32件に抑え、残りがあってもチャレンジ枠を解放。 | PostgreSQL 每次可跨账户回收最多 255 个过期会话。一台主机在删除时等待期间，另一台完成了其他账户的登录并回收了两个会话。登录请求每次最多清理 32 个会话，仍有积压时也能释放挑战名额。 |
| 🟢 [Done] | Swift signs Rust v1 device challenges after checking the locally configured account and audience byte for byte and matching the signing key ID. Rust verified a Swift signature against the frozen vector and accepted a live response once in its issuing login. | SwiftでRust v1のデバイス認証に対応。端末設定のアカウント・対象サービスをバイト単位で照合し、署名鍵IDの一致を確認。Rustで固定ベクターの署名を検証し、新規応答を発行元のログインで1回だけ受理。 | Swift 支持 Rust v1 设备挑战，签名前逐字节核对本机配置的账户、受众和签名密钥标识。Rust 使用固定向量验证了 Swift 签名，并仅在签发挑战的登录会话中接受一次新应答。 |
| 🟢 [Done] | The synchronous and asynchronous Node.js clients pass raw challenge JSON to Rust to sign the v1 binary message. Both signed the exact timestamps up to the maximum unsigned 64-bit value. Rust accepted a fresh response once and rejected the wrong login and replay. | Node.jsからRustを使ってチャレンジの生JSONに同期・非同期で応答。符号なし64ビット整数の最大値を含む時刻で両方の署名を検証。新規応答はRustが発行元のログインで1回だけ受理し、別ログインと再送を拒否。 | Node.js 将原始挑战 JSON 传给 Rust，同步或异步签署 v1 二进制消息。两种接口均保留了包括无符号 64 位最大值在内的时间戳。Rust 仅在签发挑战的登录会话中接受一次新应答，并拒绝其他会话和重放。 |
| 🟢 [Done] | Node.js async sign, verify, seal and open, including both keyrings. On macOS arm64 with Node 20, 22, 24 and 26, queued operations preserved their input bytes and the event loop advanced during concurrent signing. | Node.jsの署名・検証・暗号化・復号と両キーリングに非同期APIを実装。macOS arm64のNode 20・22・24・26で、呼び出し時の入力保持と並行署名中のイベントループの進行を確認。 | Node.js 已支持异步签名、验证、加密和解密，包括两种密钥环。在 macOS arm64 的 Node 20、22、24 和 26 上验证了输入快照，并确认并发签名期间事件循环仍可推进。 |
| 🟢 [Done] | Optional Swift Keychain seed storage. On iOS 26.2 and 26.5 simulators, restored keys signed and decrypted, duplicate saves preserved the original, and missing or corrupted seeds returned distinct errors. Injected cancellation and authentication statuses were tested on macOS and both simulators. | Swiftに任意のKeychain製品を追加。iOS 26.2・26.5シミュレータで復元鍵による署名・復号、重複保存時の旧鍵保全、項目なしとシード破損の区別を確認。macOSと両シミュレータで取消・認証失敗の返却値を注入してエラー分類を検証。 | Swift 提供可选钥匙串模块。在 iOS 26.2 和 26.5 模拟器验证了恢复密钥后的签名和解密、重复保存保留原密钥，以及区分缺失和损坏的种子。macOS 和两个模拟器均通过了注入取消及认证失败状态的分类测试。 |
| 🟢 [Done] | Optional per-request host approval for signing and decryption. On macOS WKWebView and Debian 12 WebKitGTK 2.50.6 (three runs each), a late approval expired after same-label panel replacement. The new panel needed its own decision for the same operation on the same document. | Tauriホストが署名・復号の要求ごとに承認可能。macOSのWKWebViewとDebian 12のWebKitGTK 2.50.6で各3回、同ラベルのパネル再作成後に旧要求への許可が失効し、同一文書・同一操作にも新しい承認が必要なことを確認。 | Tauri 宿主可逐次批准签名和解密。在 macOS WKWebView 与 Debian 12 WebKitGTK 2.50.6 各验证三次，同标签重建面板后，旧请求的批准失效，新面板对同一文档执行同一操作仍须单独获得批准。 |
| 🟢 [Done] | Rust authenticated document delivery binds the body, recipient key, purpose and message ID. Tests reject redirection, wrong purpose and replay, with one acceptance in 16 concurrent deliveries. | Rustで本文・受信鍵ID・用途・メッセージIDを署名に結び付けた文書配信を試作。宛先変更・用途違い・再送を拒否し、16件同時の受信で1件だけ受理することを確認。 | Rust 文档投递原型将正文、接收密钥标识、用途及消息标识一并签名。已验证拒绝转投、用途不符及重放，16 次并发投递仅接收一次。 |
| 🟢 [Done] | Rust SQLite inbox commits the receipt and document together. A fresh process rejected replays, eight competing processes imported one document, and a failed document write rolled back the receipt. | RustのSQLite受信箱で受理履歴と本文を同時にコミット。再起動後の再送拒否、8プロセス同時配送で1件だけ取り込み、本文保存失敗時の履歴ロールバックを確認。 | Rust SQLite 收件箱在同一事务中提交接收记录和正文。已验证重启后拒绝重放、八个进程并发投递仅导入一份文档，以及正文写入失败时回滚接收记录。 |
| 🟢 [Done] | Rust receivers share PostgreSQL receipts and documents in one transaction. In three races between two Docker hosts with distinct IPs on PostgreSQL 17, one import committed and one was rejected as a replay each time. A failed document write also rolled back the receipt. | Rust受信箱がPostgreSQLで受理履歴と文書を同時にコミット。異なるIPのDockerホスト2台とPostgreSQL 17で3回競合させ、毎回1件だけ保存し、他方の再送を拒否。本文保存失敗時は履歴もロールバック。 | Rust 收件箱在同一 PostgreSQL 事务中提交接收记录和文档。两台不同 IP 的 Docker 主机在 PostgreSQL 17 上并发投递三次，每次仅提交一份，另一份被判为重放。正文写入失败时接收记录也一并回滚。 |
| 🟢 [Done] | Verified PostgreSQL crash recovery during document insertion. Committed deliveries retain their receipts and bodies. Retrying the interrupted delivery from two hosts imports one document. | 文書挿入中にPostgreSQLを強制停止して復旧を検証。コミット済みの履歴・本文は保持され、中断分を2台から再配送すると1件だけ取り込まれます。 | 在插入文档期间强制停止 PostgreSQL，验证恢复后保留已提交的接收记录和正文，从两台主机重试中断的投递仅导入一份文档。 |
| 🟢 [Done] | Measured peak RSS for Rust Profile 1 signing and verification at 0–64 MiB. Both authenticated inboxes now support an inclusive envelope limit before decryption. | RustのProfile 1署名・検証を0〜64 MiBで実測。インメモリ・SQLite両受信箱で復号前に暗号文のサイズ上限を適用可能。 | 实测 Rust Profile 1 对 0–64 MiB 正文签名和验签时的峰值内存。内存和 SQLite 收件箱均支持在解密前检查密文大小上限。 |
| ⭕️ [Pending] | Verify the biometric prompt, actual user cancellation and invalidation after biometric re-enrollment on physical Apple devices. | Apple実機で生体認証画面、ユーザー操作による取消、生体情報の再登録後の失効を確認。 | 在 Apple 真机验证生物识别提示、用户实际取消及重新登记生物特征后的失效。 |

[Authenticated document delivery · 送信者認証付き文書配信 · 发送方认证文档投递](AUTHENTICATED-MESSAGES.md)

[Rust prototype and test vectors · Rust試作の使い方と固定ベクター · Rust 原型及测试向量](DEVICE-AUTH.md)

Signed bearer tokens are deferred until a consumer defines issuer, audience, lifetime and revocation requirements.

署名付きベアラートークンは、発行者・対象サービス・有効期間・失効要件が具体化した段階で設計します。

待使用方明确签发者、受众、有效期和撤销需求后，再设计签名承载令牌。

[Keyring usage · 検証鍵の使い方 · 验证密钥用法](USAGE.md#verifier-keyring)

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
