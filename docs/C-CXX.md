# C and C++ · CとC++ · C 与 C++

## Build and link · ビルドとリンク · 构建与链接

Build from the repository root with Cargo, CMake 3.21 or newer and a native C toolchain for the same architecture as Rust. Install the library and header into a directory of your choice. Windows uses the Rust MSVC target and the MSVC C/C++ toolchain. Cargo’s shared library names are documented in the Rust Reference. [Rust linkage](https://doc.rust-lang.org/stable/reference/linkage.html)

リポジトリのルートから、Cargo・CMake 3.21以降・Rustと同じアーキテクチャ向けのCツールチェーンでビルドします。ライブラリとヘッダーは任意のディレクトリにインストールできます。WindowsではRustのMSVCターゲットとMSVCのC/C++ツールチェーンを使います。

在仓库根目录使用 Cargo、CMake 3.21 或更高版本，以及与 Rust 架构一致的原生 C 工具链构建。库和头文件可安装到指定目录。在 Windows 上使用 Rust 的 MSVC 目标及 MSVC C/C++ 工具链。

```sh
cmake -S c -B target/c-build -DCMAKE_INSTALL_PREFIX="$PWD/target/c-install"
cmake --build target/c-build --config Release
cmake --install target/c-build --config Release
```

Include `pqc_kit.h` in a C or C++ source file. Configure the consumer with `-DCMAKE_PREFIX_PATH=/path/to/c-install`. For deployment, put the shared library on the platform’s runtime search path. On Windows the installer puts the DLL in `bin`, and the application can load it from its executable directory.

CまたはC++のソースで `pqc_kit.h` をインクルードし、利用側のCMakeに `-DCMAKE_PREFIX_PATH=/path/to/c-install` を指定します。配布時は共有ライブラリをOSの実行時検索パスに置きます。WindowsではDLLが `bin` に入るため、アプリの実行ファイルと同じ場所に配置できます。

在 C 或 C++ 源文件中包含 `pqc_kit.h`，并为使用方的 CMake 配置传入 `-DCMAKE_PREFIX_PATH=/path/to/c-install`。部署时，将共享库放在平台的运行时搜索路径上。Windows 的 DLL 安装在 `bin`，可放在应用可执行文件所在的目录。

```cmake
find_package(PQCKit CONFIG REQUIRED)
target_link_libraries(my_app PRIVATE PQCKit::PQCKit)
```

## API and ownership · APIと所有権 · API 与所有权

| API | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| `pqc_kit_recipient_*`, `pqc_kit_signer_*` | Generate or restore a key, export its seed, or extract the public key. | 鍵の生成・復元、シードの書き出し、公開鍵の取得。 | 生成或恢复密钥、导出种子、获取公钥。 |
| `pqc_kit_seal`, `pqc_kit_open` | Encrypt or decrypt Profile 1 envelopes. | Profile 1形式で暗号化・復号。 | 加密和解密 Profile 1 信封。 |
| `pqc_kit_sign`, `pqc_kit_verify` | Create and verify detached signatures. | 分離署名の作成・検証。 | 生成和验证分离式签名。 |
| `pqc_kit_signer_key_id`, `pqc_kit_respond` | Compute a signing key ID and answer a Rust login challenge. | 署名鍵IDの取得とRustのログインチャレンジへの応答。 | 计算签名密钥 ID 并应答 Rust 登录挑战。 |

All operations with an output pointer return a status and transfer ownership only on `PQC_KIT_OK`. Free each key or buffer with its matching function. `pqc_kit_buffer_view` borrows read-only bytes until the buffer is freed. Byte counts exclude any string terminator, and an empty input can use `{NULL, 0}`. Exported seeds and decrypted plaintext are cleared when their buffers are freed. Applications protect any copies and authenticate public keys before use. Keep the library loaded until all handles are freed. A C++ caller can use `std::unique_ptr` with the matching free function as its deleter. [Public header](../c/include/pqc_kit.h) · [C example](../c/tests/profile.c) · [C++ example](../c/tests/device.cpp)

出力ポインタを受け取る関数は、`PQC_KIT_OK` のときに所有権を呼び出し元に渡します。鍵とバッファは対応する解放関数で解放します。`pqc_kit_buffer_view` が返す読み取り専用のバイト列は、バッファを解放するまで有効です。長さに文字列の終端は含めず、空の入力には `{NULL, 0}` を使えます。エクスポートしたシードや復号した平文は元のバッファを解放すると消去されます。コピーの保護と公開鍵の本人確認は利用側で行います。すべてのハンドルを解放するまでライブラリをロードした状態に保ってください。C++では対応する解放関数を `std::unique_ptr` のデリータに指定できます。[公開ヘッダー](../c/include/pqc_kit.h) · [Cの例](../c/tests/profile.c) · [C++の例](../c/tests/device.cpp)

接收输出指针的函数仅在返回 `PQC_KIT_OK` 时移交所有权。每个密钥和缓冲区均用对应的释放函数处理。`pqc_kit_buffer_view` 返回只读视图，在缓冲区释放前有效。字节长度不含字符串终止符，空输入可使用 `{NULL, 0}`。释放导出种子或解密明文的缓冲区时，库会清除原缓冲区。应用负责保护自己的副本，并在使用前验证公钥身份。所有句柄释放前应保持库处于加载状态。C++ 可将对应释放函数用作 `std::unique_ptr` 的删除器。[公共头文件](../c/include/pqc_kit.h) · [C 示例](../c/tests/profile.c) · [C++ 示例](../c/tests/device.cpp)

For device login, pass the raw challenge JSON and the account and audience from trusted local configuration. Submit the returned JSON with the issuing attempt. The Rust service handles expiry, replay rejection and sessions. [HTTP login](LOGIN.md)

端末ログインではチャレンジのJSON本文と、信頼できる端末設定から取得したアカウント・対象サービスを渡します。返されたJSONは発行元のログイン試行に提出します。期限の検証、再送の拒否、セッション管理はRustサービスが担当します。[HTTPログイン](LOGIN.md)

设备登录时传入原始挑战 JSON，以及可信本地配置中的账户和受众。将返回的 JSON 提交至签发挑战的登录尝试。Rust 服务负责检查有效期、防止重放和管理会话。[HTTP 登录](LOGIN.md)

## Consumer tests · 利用側のテスト · 使用方测试

The C and C++ consumers link to the installed package. To include the HTTP login tests, build the Rust server and configure the tests with its executable path and Python 3 available.

CとC++のテストはインストール済みのパッケージにリンクします。HTTPログインも検証する場合はRustサーバーをビルドし、実行ファイルのパスとPython 3を使用できる環境でテストを構成します。

C 和 C++ 测试链接已安装的包。若需测试 HTTP 登录，请先构建 Rust 服务，并在配置测试时指定其可执行文件路径，同时提供 Python 3。

```sh
cargo build --locked -p pqc-login
cmake -S c/tests -B target/c-consumers -DCMAKE_PREFIX_PATH="$PWD/target/c-install" \
  -DPQC_LOGIN_SERVER="$PWD/target/debug/pqc-login"
cmake --build target/c-consumers --config Release
ctest --test-dir target/c-consumers -C Release --output-on-failure
```

### Windows x64 (MSVC)

The Windows workflow publishes an archive named `pqc-kit-windows-x64-msvc-<attempt>`. Download it from a successful run and extract it. It contains the DLL in `bin`, the import library in `lib`, the header in `include`, the CMake package and the MIT license. Pass the extracted directory to the consumer as `CMAKE_PREFIX_PATH`. The separate MSVC test job downloads this archive by artifact ID and verifies its digest before linking. [Windows workflow runs](https://github.com/matsushibadenki/PQC-kit/actions/workflows/windows-c-cxx.yml)

Windowsワークフローの成功した実行から `pqc-kit-windows-x64-msvc-<attempt>` を取得し、展開します。成果物には `bin` のDLL、`lib` のインポートライブラリ、`include` のヘッダー、CMakeパッケージ、MITライセンスが入っています。展開先を利用側の `CMAKE_PREFIX_PATH` に指定します。検証用のMSVCジョブは成果物IDで取得し、ダイジェストを照合してからリンクします。[Windowsワークフローの実行結果](https://github.com/matsushibadenki/PQC-kit/actions/workflows/windows-c-cxx.yml)

从成功的 Windows 工作流运行中下载 `pqc-kit-windows-x64-msvc-<attempt>` 并解压。归档包含 `bin` 中的 DLL、`lib` 中的导入库、`include` 中的头文件、CMake 包和 MIT 许可证。将解压目录设为使用方的 `CMAKE_PREFIX_PATH`。独立的 MSVC 测试作业按制品 ID 下载该归档，并在链接前校验摘要。[Windows 工作流运行记录](https://github.com/matsushibadenki/PQC-kit/actions/workflows/windows-c-cxx.yml)

To build and test from source, use PowerShell at the repository root with the x64 Rust MSVC toolchain, Visual Studio 2026 with the C++ workload, CMake 4.2 or later and Python 3. [Windows runner tools](https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-VS2026-Readme.md)

ソースからビルド・検証する場合は、リポジトリのルートでPowerShellを開き、x64版Rust MSVCツールチェーン、C++ワークロード付きVisual Studio 2026、CMake 4.2以降、Python 3を使用します。

若从源码构建并测试，请在仓库根目录打开 PowerShell，使用 x64 Rust MSVC 工具链、已安装 C++ 工作负载的 Visual Studio 2026、CMake 4.2 或更新版本和 Python 3。

```powershell
$env:RUSTUP_TOOLCHAIN = '1.99.1-x86_64-pc-windows-msvc'
$env:AWS_LC_SYS_PREBUILT_NASM = '1'
rustup toolchain install $env:RUSTUP_TOOLCHAIN --profile minimal
cmake -S c -B target/c-build -G "Visual Studio 18 2026" -A x64
cmake --build target/c-build --config Release
cmake --install target/c-build --config Release --prefix "$PWD/target/c-install"
cargo build --locked -p pqc-login
cmake -S c/tests -B target/c-consumers -G "Visual Studio 18 2026" -A x64 `
  "-DCMAKE_PREFIX_PATH=$PWD/target/c-install" `
  "-DPQC_LOGIN_SERVER=$PWD/target/debug/pqc-login.exe"
cmake --build target/c-consumers --config Release
ctest --test-dir target/c-consumers -C Release --output-on-failure --no-tests=error
```
