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
