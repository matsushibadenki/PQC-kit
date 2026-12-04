# Roadmap · ロードマップ · 路线图

| Status | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| 🟢 [Done] | Hybrid encryption and two-part signatures across four packages | 4つのパッケージでハイブリッド暗号化と二重署名を実装 | 四个软件包均已实现混合加密和双重签名 |
| 🟢 [Done] | Bidirectional Swift ↔ Node.js/Rust interoperability on macOS, including binary messages | macOSでSwiftとNode.js／Rustの暗号文・署名を双方向に交換して検証 | 在 macOS 上双向验证 Swift 与 Node.js／Rust 生成的密文及签名 |
| 🟢 [Done] | Reject altered headers, payloads, signatures and incorrect keys | ヘッダー・本文・署名の改変と鍵の取り違えをテスト | 测试篡改标头、正文、签名及使用错误密钥的情况 |
| 🟢 [Done] | Tauri mock-runtime IPC round trip and per-webview document access | Tauriの模擬ランタイムでIPC往復とWebView間のハンドル分離を確認 | 在 Tauri 模拟运行时验证 IPC 往返及不同 WebView 的句柄隔离 |
| 🟢 [Done] | Swift encryption and signature tests on iOS 26.2 Simulator (iPhone 17 Pro) | iOS 26.2のiPhone 17 Proシミュレータで暗号化・署名の2テストに合格 | 在 iOS 26.2 的 iPhone 17 Pro 模拟器上通过加密与签名两项测试 |
| 🟢 [Done] | Frozen Profile 1 envelopes, keys and signatures checked against an independent generator | 独立生成した鍵・暗号文・署名を固定し、3言語で互換性を検証 | 使用独立生成器冻结密钥、密文和签名，并通过三种语言验证 |
| 🟢 [Done] | Recipient key rotation across Swift, Rust, Node.js and Tauri, including archived envelopes | 4環境で受信鍵の更新と旧暗号文の復号に対応 | 四个环境均支持接收密钥轮换及历史密文解密 |
| 🟠 [Next] | Produce target-specific Node packages and verify installation in a clean consumer project | ターゲット別のNodeパッケージを作成し、新規の利用側プロジェクトで導入を検証 | 生成各平台的 Node 软件包，并在全新使用方项目中验证安装 |
| 🔴 [Later] | Evaluate future profile revisions against the frozen corpus | 固定データを基準に将来のプロファイル改訂を評価 | 以固定测试数据为基准评估后续方案版本 |
| ⭕️ [Pending] | Independent protocol review before the stable release | 安定版に向けた第三者によるプロトコルレビュー | 稳定发布前进行独立协议审查 |
| ⭕️ [Pending] | Physical iOS devices and native Windows/Linux hosts | iOS実機とWindows／Linuxネイティブ環境での動作確認 | 在 iOS 真机及 Windows、Linux 原生环境上验证 |

Local validation · 検証環境 · 验证环境 — Apple Silicon, macOS 27.2.1, Swift 6.4.2, Xcode 27.2, Node.js 26.13.0, Rust 1.99.1. [Reproduce / 再実行 / 复现](USAGE.md#tests--テスト--测试)
