# PQC Kit for Node.js

## Install · 導入 · 安装

Choose the archive matching the **Node.js process** OS and CPU. Linux packages also specify the C library. Install the archive in the consuming project with Node.js 20+ and npm. The archive contains the native addon, CommonJS entry point, TypeScript declarations and license notices. Installation works offline with lifecycle scripts disabled.

利用する **Node.jsプロセス** のOS・CPUに合うアーカイブを選んでください。Linux版にはCライブラリ名も付きます。Node.js 20以降とnpmで利用側プロジェクトに導入できます。ネイティブモジュール・CommonJS・型定義・ライセンス表記を同梱しており、インストール時のRustビルドは不要です。

请选择与 **Node.js 进程**的操作系统和 CPU 匹配的归档。Linux 包还会注明 C 库。使用 Node.js 20 及以上和 npm 在项目中安装。归档内含原生模块、CommonJS 入口、类型声明和许可证，可离线安装，无需在使用方编译 Rust。

```sh
node -p "process.platform + '-' + process.arch"
# Example · 例 · 示例
npm install --offline --ignore-scripts ./pqc-kit-native-0.1.0-darwin-arm64.tgz
```

```js
import { Recipient, Signer, seal, verify } from 'pqc-kit-native';
// CommonJS: const { Recipient, Signer, seal, verify } = require('pqc-kit-native');

const recipient = Recipient.generate();
const signer = Signer.generate();
const envelope = seal(recipient.publicKey, Buffer.from('hello'));
const signature = signer.sign(envelope);
if (!verify(signer.publicKey, envelope, signature)) throw new Error('Invalid signature');
const plaintext = recipient.open(envelope);
```

Public keys must come from an authenticated source. Protect private seeds when storing keys. The project-specific envelope and signature format awaits independent review.  
公開鍵は本人確認済みの経路から取得し、保管する秘密シードを保護してください。独自の暗号文・署名形式は第三者レビュー待ちです。  
请从已验证身份的渠道获取公钥，并保护保存的私钥种子。项目的密文与签名封装格式尚待独立审查。

## Build from source · 配布物の作成 · 从源码打包

From the repository root, use Node.js for the target platform, npm, Cargo with the matching Rust target and the native prerequisites for AWS-LC. The command builds the locked dependency graph, packs into a temporary directory, installs into a fresh project with an empty npm cache, then tests the public APIs against the frozen cryptographic fixtures. After validation it writes the archive to `nodejs/dist/` and prints its SHA-256 digest.

リポジトリのルートで以下を実行します。対象のNode.js・npm・RustターゲットとAWS-LCのビルド環境が必要です。固定された依存関係でビルドし、空のnpmキャッシュを使った新規プロジェクトで固定暗号文・署名の互換性を確認します。合格すると `nodejs/dist/` に保存し、SHA-256を表示します。

在仓库根目录执行以下命令。需要目标平台的 Node.js、npm、相应的 Rust 编译目标和 AWS-LC 构建工具。命令按锁定依赖构建，在使用空 npm 缓存的新项目中验证固定密文与签名，通过后将归档写入 `nodejs/dist/`，并输出 SHA-256。

```sh
npm --prefix nodejs run pack:native
# Check an existing archive · 作成済み配布物の再検証 · 重新验证已有归档
npm --prefix nodejs run test:packed -- ./dist/pqc-kit-native-0.1.0-darwin-arm64.tgz
```

## Native runner checks · ネイティブ環境の導入テスト · 原生环境安装测试

| Trigger · 実行条件 · 触发条件 | Targets · 対象 · 目标 |
| --- | --- |
| Pull request changing the Node package, Rust core, fixtures or their build inputs | Windows x64 |
| Actions → **Node native packages** → **Run workflow** | Windows x64 |
| **Run workflow** with `all_targets` enabled | Windows x64, macOS arm64/x64, Linux glibc arm64/x64 |

The build job uses Rust 1.99.1 and Node.js 22. It checks the target against the running Node process and uploads the tested tarball. Two fresh runners download that artifact by ID and compare its SHA-256 with the build job’s output before npm installs it. They run CommonJS and ESM against the frozen Profile 1 fixtures on Node.js 20 and 24. The Windows target uses MSVC and can use the NASM objects shipped by the locked AWS-LC crate. Select a run with passing install jobs when retrieving its archive.

ビルドジョブはRust 1.99.1とNode.js 22を使い、実際のOS・CPUが指定ターゲットと一致することを確認して、テスト済みのtarballを保存します。別々のランナーが同じ成果物をIDで取得し、ビルド時のSHA-256と照合してからオフラインで導入します。Node.js 20と24のそれぞれで、CommonJS・ESM経由の固定暗号文の復号、署名検証、旧鍵での復号を確認します。WindowsではMSVCを使用し、NASMがない場合は固定バージョンのAWS-LCが同梱するオブジェクトを使用できます。配布物は導入テストが成功した実行から取得してください。

构建作业使用 Rust 1.99.1 和 Node.js 22，核对实际平台后上传测试过的归档。两个全新的运行器按 ID 下载同一归档，先比对构建作业记录的 SHA-256，再离线安装。它们在 Node.js 20 和 24 上通过 CommonJS 和 ESM 验证固定密文、签名及旧密钥解密。Windows 使用 MSVC，缺少 NASM 时可以使用锁定版本的 AWS-LC 自带的目标文件。请从安装测试通过的运行记录中获取归档。

To repeat the digest check locally, append `--sha256` and the build log’s 64-digit hexadecimal digest to `test:packed`.

ローカルで同じ照合を行う場合は、`test:packed` のアーカイブ引数の後に `--sha256` とビルドログの64桁の16進数を指定します。

要在本地重复校验，请在 `test:packed` 的归档参数后添加 `--sha256` 和构建日志中的64位十六进制摘要。

## Release candidates · リリース候補の照合 · 候选版本校验

In Actions, run **Release candidate verification** on the candidate branch or tag. It tests five native archives with Node.js 20 and 24, runs the macOS interoperability and iOS simulator suites, exercises the Linux and Windows WebViews, and checks PostgreSQL inbox concurrency and crash recovery. When all checks pass, download `pqc-verification-<commit>-<attempt>`. Compare the full commit in `verification.json` with your intended revision. Each archive entry links to the tested artifact and records the SHA-256 of its `.tgz`, both Node versions and their workflow attempts.

Actionsで候補のブランチまたはタグを選び、**Release candidate verification** を実行します。5種類の配布物をNode.js 20・24で検証し、macOSの相互運用、iOSシミュレータ、Linux・WindowsのWebView、PostgreSQL受信箱の同時配送と異常終了後の復旧も検証します。全項目の合格後に `pqc-verification-<commit>-<attempt>` を取得し、`verification.json` のコミット全文が対象のリビジョンと一致することを確認してください。配布物ごとに、取得先、`.tgz` のSHA-256、テストに使ったNode.jsのバージョンと実行履歴へのリンクが記録されます。

在 Actions 中选择候选分支或标签，运行 **Release candidate verification**。工作流使用 Node.js 20 和 24 测试五种原生归档，同时运行 macOS 互操作测试、iOS 模拟器测试、Linux 和 Windows WebView 测试，以及 PostgreSQL 收件箱的并发投递和崩溃恢复测试。全部通过后，下载 `pqc-verification-<commit>-<attempt>`，核对 `verification.json` 中的完整提交哈希。每个归档条目都包含下载链接、`.tgz` 的 SHA-256、两个 Node.js 版本及对应的运行记录链接。

The `conformance` entry contains the Profile 1 results for Rust, Node.js and Swift on macOS 26 arm64, with the producing artifact and attempt, runtime versions, and SHA-256 digests of the corpus and report. The verification artifact includes the original report as `pqc-profile1.json`. The assembly job compares the reported corpus digest with the candidate checkout and checks the commit, platform, runtimes, case counts and required results. A missing or skipped report or a mismatch prevents publication. CI checks those rejection paths with copies of the downloaded inputs before publishing the candidate record. [Conformance guide](RELEASE-ASSURANCE.md)

`conformance` 欄には、macOS 26 arm64で実行したRust・Node.js・SwiftのProfile 1適合性結果、成果物と試行へのリンク、ランタイムの版、コーパスとレポートのSHA-256が入ります。元のレポートも `pqc-profile1.json` として同梱します。集約ジョブは候補コミットのコーパスからハッシュを計算し、対象コミット、環境、ランタイム、ケース数、必須結果を照合します。欠落・スキップ・不一致がある場合、検証記録は発行されません。CIでは取得した候補の入力を使い、発行前にこれらの拒否動作を確認します。

`conformance` 字段包含在 macOS 26 arm64 上运行 Rust、Node.js 及 Swift 的 Profile 1 兼容性结果、制品及运行尝试链接、运行时版本，以及语料库和报告的 SHA-256。验证制品同时包含原始报告 `pqc-profile1.json`。汇总作业以候选提交的语料库计算摘要，核对提交、平台、运行时、用例数及必需结果。报告缺失、跳过或不一致均会阻止发布验证记录。CI 在发布前使用下载的候选输入复验这些拒绝路径。

The `android` entry links to the verified arm64-v8a AAR. The `windowsSdk` entry links to the Windows x64 MSVC SDK ZIP, its build attempt and the four C and C++ test results from the separate MSVC consumer job. The record job downloads both artifacts by ID and recomputes the SHA-256 of the AAR and the original SDK ZIP. Place those files and the five extracted `.tgz` files beside `SHA256SUMS` for the command below. Keep the SDK ZIP intact when checking its digest. To verify one Node.js archive, run `test:packed` on its target platform with the digest from the record. Save the record and packages before the CI artifacts expire.

`android` 欄には検証済みarm64-v8a AARへのリンクが入ります。`windowsSdk` 欄にはWindows x64 MSVC SDKのZIPへのリンク、ビルドの試行、別のMSVCジョブで実行したC・C++の4テストの結果が入ります。記録ジョブは両成果物をIDで取得し、AARとSDKの元のZIPのSHA-256を再計算します。照合する際はこの2ファイルと各成果物から取り出した5個の `.tgz` を `SHA256SUMS` と同じディレクトリに置いてください。SDKのZIPは展開する前のファイルを使います。Node.js配布物を1件だけ確認する場合は、対象環境で記録のダイジェストを指定して `test:packed` を実行できます。CIの保存期限までに記録と配布物を保管してください。

`android` 字段包含已验证的 arm64-v8a AAR 链接。`windowsSdk` 字段包含 Windows x64 MSVC SDK ZIP 的链接、构建尝试，以及独立 MSVC 作业中的四项 C 与 C++ 测试结果。记录作业按制品 ID 下载两份制品，重新计算 AAR 和 SDK 原始 ZIP 的 SHA-256。校验时，将这两个文件和从各制品提取的五个 `.tgz` 文件放在 `SHA256SUMS` 所在目录。校验 SDK 摘要时使用未解压的 ZIP 文件。单独验证某个 Node.js 归档时，可在目标平台上使用记录中的摘要运行 `test:packed`。请在 CI 制品过期前保存记录和各安装包。

```sh
shasum -a 256 -c SHA256SUMS
```
