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

<a id="login-approval"></a>
## Per-login approval · ログインごとの承認 · 逐次登录授权

`pqc_kit_respond_with_approval` takes the account, service origin and full 32-byte key ID from trusted local enrollment. It checks the challenge against them and validates the v1 format and 120-second interval before calling the host. The host must obtain fresh OS approval and unlock the seed for this request. The SDK provides no OS prompt or storage. Use a dedicated login key. The low-level `pqc_kit_respond` accepts a reusable signer without prompting.

`pqc_kit_respond_with_approval` には、端末の信頼できる登録情報からアカウント、サービスのオリジン、32バイトの完全な鍵IDを渡します。SDKはこれらの一致、v1形式、発行から期限までの間隔が120秒であることを確認してから、アプリを呼び出します。アプリ側でOSの本人確認とシードの保護・復元を実装し、毎回承認を求めてください。鍵はログイン専用にします。既存の `pqc_kit_respond` は保持中の署名鍵を承認なしで使える低レベルAPIです。

调用 `pqc_kit_respond_with_approval` 时，请从可信的本地登记信息读取账户、服务源和完整的 32 字节密钥 ID。SDK 核对这些信息、v1 格式及签发至到期的 120 秒间隔后才调用应用。应用负责安全存储种子，每次通过系统验证身份后再解锁种子。请使用登录专用密钥。底层 `pqc_kit_respond` 可直接使用已加载的签名密钥，无需再次授权。

```c
/* Host implementation uses context to identify the trusted account and key. */
pqc_kit_status approve_login(void *context, uint8_t seed[PQC_KIT_SIGNER_SEED_SIZE]);

pqc_kit_status answer(pqc_kit_bytes body, pqc_kit_bytes account, pqc_kit_bytes origin,
                      pqc_kit_bytes key_id, void *context, pqc_kit_buffer **response)
{
    return pqc_kit_respond_with_approval(body, account, origin, key_id,
                                         approve_login, context, response);
}
```

The synchronous callback writes exactly 64 bytes on approval and returns `PQC_KIT_OK`. Return `PQC_KIT_USER_CANCELLED` on cancellation. Any other failure becomes `PQC_KIT_CREDENTIAL_UNAVAILABLE`. Never keep the seed pointer or let a C++ exception cross the callback. Rust clears the temporary seed buffer on return from key restoration or failure, checks the restored key ID and drops the signer within the call. Send only a successful response, then free it. The server enforces expiry and replay protection.

同期コールバックは承認時に64バイトを書き込み、`PQC_KIT_OK` を返します。取消時は `PQC_KIT_USER_CANCELLED` を返し、それ以外のコールバック失敗は `PQC_KIT_CREDENTIAL_UNAVAILABLE` になります。ポインタを保持せず、C++例外はコールバック内で処理してください。Rustは鍵の復元後または失敗時に一時シードを消去し、復元した鍵のIDを照合します。署名鍵の寿命はこの呼び出しに限られます。成功時のみ応答を送信し、バッファを解放します。期限判定と再送拒否はサーバーが行います。

同步回调在授权后写入恰好 64 字节，返回 `PQC_KIT_OK`。取消时返回 `PQC_KIT_USER_CANCELLED`，其余回调失败均映射为 `PQC_KIT_CREDENTIAL_UNAVAILABLE`。不得保留种子指针，C++ 异常须在回调内处理。Rust 在恢复密钥后或失败时清除临时种子，核对恢复的密钥 ID，并在本次调用内释放签名密钥。仅在成功时发送应答，随后释放缓冲区。服务端负责检查到期时间和防重放。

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

<a id="windows-login"></a>
### Windows DPAPI and Windows Hello · Windowsの鍵保護と本人確認 · Windows 密钥保护和身份验证

On Windows 11, include `pqc_kit_windows.h` and link `PQCKit::WindowsLogin` from the SDK. Call `pqc_kit_windows_create_login_key` once and enroll the returned public key with Rust. Save its full key ID with the account and service origin in trusted local configuration. The SDK saves the seed under that ID in the current user's registry, encrypted with user-scoped DPAPI.

Windows 11では `pqc_kit_windows.h` をインクルードし、SDKの `PQCKit::WindowsLogin` にリンクします。初回だけ `pqc_kit_windows_create_login_key` を呼んで公開鍵をRustに登録します。信頼できる端末設定に完全な鍵ID、アカウント、サービスのオリジンを保存してください。SDKはユーザー単位のDPAPIでシードを暗号化し、鍵IDを使って現在のユーザーのレジストリに保存します。

在 Windows 11 上包含 `pqc_kit_windows.h` 并链接 SDK 的 `PQCKit::WindowsLogin`。首次调用 `pqc_kit_windows_create_login_key`，向 Rust 服务登记返回的公钥。将完整密钥 ID、账户及服务源保存到可信本地配置。SDK 使用当前用户范围的 DPAPI 加密种子，并以密钥 ID 为索引保存到该用户的注册表。

```cmake
find_package(PQCKit CONFIG REQUIRED)
target_link_libraries(my_app PRIVATE PQCKit::WindowsLogin)
```

Call `pqc_kit_windows_respond` on a background thread in the interactive user session with the raw challenge, locally configured account, origin, key ID and prompt. Supply the active window's `HWND` from the same process and keep its UI thread responsive until the operation returns. Each call for a matching challenge requests Windows Hello through that window. Verification unlocks the seed for that response. Submit the response only on `PQC_KIT_OK`. Cancellation returns `PQC_KIT_USER_CANCELLED`. Missing or damaged credentials and unavailable Hello return `PQC_KIT_CREDENTIAL_UNAVAILABLE`. DPAPI protects the stored seed under the Windows user account. Processes already running with access to that profile are within this trust boundary. Revoke the key at the server before deleting the local copy with `pqc_kit_windows_remove_login_key`. [DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata) · [Windows Hello desktop interop](https://learn.microsoft.com/en-us/windows/win32/api/userconsentverifierinterop/nf-userconsentverifierinterop-iuserconsentverifierinterop-requestverificationforwindowasync)

対話セッションのバックグラウンドスレッドから `pqc_kit_windows_respond` を呼びます。チャレンジの生データ、信頼できる端末設定のアカウント・オリジン・鍵ID・表示文言を渡します。同じプロセスのアクティブウィンドウの `HWND` を指定し、処理完了までUIスレッドを動かしておきます。チャレンジが設定と一致するたびに、そのウィンドウを使ってWindows Helloで本人確認します。成功時に限り、その応答のためにシードを復元します。`PQC_KIT_OK` の場合だけ送信してください。取消は `PQC_KIT_USER_CANCELLED`、資格情報の欠損や破損、Helloが利用できない場合は `PQC_KIT_CREDENTIAL_UNAVAILABLE` です。DPAPIの保護はWindowsユーザー単位で、そのプロファイルにアクセスできるプロセスは同じ信頼境界に入ります。サーバーで鍵を失効させてから `pqc_kit_windows_remove_login_key` で端末側を削除します。

在交互式用户会话的后台线程中调用 `pqc_kit_windows_respond`，传入原始挑战、本地配置的账户、源、密钥 ID 和提示文案。传入同一进程的活动窗口 `HWND`，并确保操作期间 UI 线程可响应。挑战匹配时，每次都通过该窗口请求 Windows Hello 验证。通过后只为该应答恢复种子。仅在返回 `PQC_KIT_OK` 时提交应答。取消返回 `PQC_KIT_USER_CANCELLED`，凭据缺失、损坏或 Hello 不可用返回 `PQC_KIT_CREDENTIAL_UNAVAILABLE`。DPAPI 保护范围为 Windows 用户账户，已能访问该用户配置文件的进程位于同一信任边界。先在服务端撤销密钥，再用 `pqc_kit_windows_remove_login_key` 删除本地记录。

### Windows x64 (MSVC)

The Windows workflow publishes an archive named `pqc-kit-windows-x64-msvc-<attempt>`. Download it from a successful run and extract it. It contains the DLL in `bin`, the import library and Windows login adapter in `lib`, the public headers in `include`, the CMake package and the MIT license. Pass the extracted directory to the consumer as `CMAKE_PREFIX_PATH`. The separate MSVC test job downloads this archive by artifact ID and verifies its digest before linking. [Windows workflow runs](https://github.com/matsushibadenki/PQC-kit/actions/workflows/windows-c-cxx.yml)

Windowsワークフローの成功した実行から `pqc-kit-windows-x64-msvc-<attempt>` を取得し、展開します。成果物には `bin` のDLL、`lib` のインポートライブラリとWindowsログインアダプター、`include` の公開ヘッダー、CMakeパッケージ、MITライセンスが入っています。展開先を利用側の `CMAKE_PREFIX_PATH` に指定します。検証用のMSVCジョブは成果物IDで取得し、ダイジェストを照合してからリンクします。[Windowsワークフローの実行結果](https://github.com/matsushibadenki/PQC-kit/actions/workflows/windows-c-cxx.yml)

从成功的 Windows 工作流运行中下载 `pqc-kit-windows-x64-msvc-<attempt>` 并解压。归档包含 `bin` 中的 DLL、`lib` 中的导入库和 Windows 登录适配器、`include` 中的公共头文件、CMake 包和 MIT 许可证。将解压目录设为使用方的 `CMAKE_PREFIX_PATH`。独立的 MSVC 测试作业按制品 ID 下载该归档，并在链接前校验摘要。[Windows 工作流运行记录](https://github.com/matsushibadenki/PQC-kit/actions/workflows/windows-c-cxx.yml)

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

### Interactive reboot test · 再起動を含む対話テスト · 重启交互测试

In an interactive Windows 11 session with Windows Hello configured, run the first two commands below before restarting Windows. When each test opens a window, approve its first prompt and cancel its second. Sign back into the same Windows user account after restarting and run the final two commands. The test compares Windows boot times and uses the public key recorded before reboot. Each pair of challenges must produce one response and one session. On success the last phase deletes the test credential. Use a new state filename for each repeat.

Windows Helloを設定済みのWindows 11で、再起動前に最初の2コマンドを実行します。それぞれのウィンドウで1回目を承認し、2回目を取り消します。再起動後、同じWindowsユーザーにサインインし、残りの2コマンドを実行してください。Windowsの起動時刻が変わったことを照合し、再起動前と同じ公開鍵で検証します。2つのチャレンジにつき応答とセッションは1件ずつです。後半の検証に成功するとテスト用の資格情報を削除します。再実行時は新しい状態ファイル名を指定します。

在已配置 Windows Hello 的 Windows 11 交互式会话中，重启前运行下方前两条命令。每次测试中批准第一个提示并取消第二个提示。重启后登录同一个 Windows 用户，再运行后两条命令。测试比较 Windows 启动时间，并使用重启前记录的公钥。每对挑战须仅产生一次应答和一个会话。后半段通过后会删除测试凭据。重试时请指定新的状态文件名。

```powershell
python c/tests/windows_login.py before target/debug/pqc-login.exe target/c-consumers/pqc_c/Release/pqc_c.exe target/hello-c.json
python c/tests/windows_login.py before target/debug/pqc-login.exe target/c-consumers/pqc_cpp/Release/pqc_cpp.exe target/hello-cpp.json
# Restart Windows and open PowerShell at the repository root again.
python c/tests/windows_login.py after target/debug/pqc-login.exe target/c-consumers/pqc_c/Release/pqc_c.exe target/hello-c.json
python c/tests/windows_login.py after target/debug/pqc-login.exe target/c-consumers/pqc_cpp/Release/pqc_cpp.exe target/hello-cpp.json
```
