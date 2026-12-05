# Android Java · Android向けJava · Android Java 支持

The AAR exposes Profile 1 encryption and signatures through `org.pqckit.PqcKit`. It bundles the Rust core for `arm64-v8a` and declares a minimum Android API level of 24. The Java sample consumes the release AAR as a file, just as a separate application would.

AARの `org.pqckit.PqcKit` からProfile 1の暗号化と署名を利用できます。`arm64-v8a` 用のRustコアを同梱し、最小APIレベルは24です。Javaサンプルは外部アプリと同じ方法でリリースAARをファイルとして取り込みます。

AAR 通过 `org.pqckit.PqcKit` 提供 Profile 1 加密和签名接口，内含 `arm64-v8a` 架构的 Rust 核心，最低 Android API 级别为 24。Java 示例像独立应用一样直接使用发行版 AAR 文件。

## Build and install · ビルドと導入 · 构建与接入

Use JDK 21, Python 3, rustup, and an Android SDK with platform 35, build-tools 35.0.0 and NDK 28.2.13676358. Set `JAVA_HOME` and `ANDROID_HOME`, and put rustup’s Cargo and rustc first on `PATH`. The native build script supports macOS and Linux hosts.

JDK 21、Python 3、rustup、Android SDK（platform 35、build-tools 35.0.0、NDK 28.2.13676358）を使用します。`JAVA_HOME` と `ANDROID_HOME` を設定し、rustupのCargoとrustcを `PATH` の先頭に置きます。ネイティブビルドはmacOS・Linuxホスト用です。

构建需要 JDK 21、Python 3、rustup，以及 Android SDK 的 platform 35、build-tools 35.0.0 和 NDK 28.2.13676358。设置 `JAVA_HOME` 和 `ANDROID_HOME`，并将 rustup 的 Cargo 和 rustc 放在 `PATH` 首位。原生构建脚本面向 macOS 和 Linux 主机。

```sh
export PATH="$HOME/.cargo/bin:$PATH"
rustup target add aarch64-linux-android
./android/gradlew -p android :library:assembleRelease
```

Copy `android/library/build/outputs/aar/library-release.aar` to the application's `libs/` directory and add the following dependency.

生成された `android/library/build/outputs/aar/library-release.aar` をアプリの `libs/` にコピーし、次の依存関係を追加します。

将生成的 `android/library/build/outputs/aar/library-release.aar` 复制到应用的 `libs/` 目录，然后添加以下依赖。

```gradle
dependencies { implementation files('libs/library-release.aar') }
```

## CI build · CIビルド · CI 构建

The Android workflow runs for pull requests and pushes to `main` that change the Android package, Rust core, workspace dependencies or shared fixtures. It builds the release AAR, then checks that the Java sample APK contains the same arm64 JNI library and that the instrumentation APK contains the seven fixtures in their original form. A successful run provides the AAR as `pqc-android-arm64-v8a-<attempt>`, with the attempt number distinguishing reruns.

Androidパッケージ、Rustコア、ワークスペースの依存定義、共通テストデータを変更するPRと `main` へのpushでCIが動きます。リリースAARを生成し、JavaサンプルAPK内のarm64 JNIライブラリがAAR内のものと一致すること、テストAPK内の固定データ7件が原本と一致することを確認します。成功した実行から、実行回数を末尾に付けた `pqc-android-arm64-v8a-<attempt>` という名前でAARを取得できます。

修改 Android 包、Rust 核心、工作区依赖定义或共享测试数据的拉取请求和推送到 `main` 的提交会触发 CI。工作流构建发行版 AAR，核对 Java 示例 APK 中的 arm64 JNI 库与 AAR 一致，并逐字节比对测试 APK 中的七个固定测试文件。成功后可下载名为 `pqc-android-arm64-v8a-<attempt>` 的 AAR 构建产物，末尾的运行次数可区分重跑结果。

```sh
./android/gradlew -p android --no-daemon :library:assembleRelease :sample:assembleDebug :sample:assembleDebugAndroidTest
python3 android/verify-packages.py
```

[GitHub Actions workflow · ワークフロー定義 · 工作流定义](../.github/workflows/android.yml) · [Release candidate checksums · リリース候補のSHA-256照合 · 候选版本摘要校验](NODE-DISTRIBUTION.md#release-candidates--リリース候補の照合--候选版本校验)

## Java API

```java
byte[] envelope = PqcKit.seal(recipientPublicKey, document);
byte[] signature = PqcKit.sign(signerSeed, envelope);
if (!PqcKit.verify(trustedSignerPublicKey, envelope, signature)) {
    throw new GeneralSecurityException("Signature verification failed");
}
byte[] plaintext = PqcKit.open(recipientSeed, envelope);
```

For an example that checks the signature before decryption, see the sample below. The methods are synchronous. Generate separate seeds with `newRecipientSeed()` and `newSignerSeed()`, protect them as private keys and clear temporary arrays after use. Invalid signatures return `false`. Invalid keys for key derivation, signing or encryption and failed decryption throw `GeneralSecurityException`.

復号前に署名を確認する例は下記のサンプルにあります。APIは同期式です。受信用と署名用のシードを `newRecipientSeed()` と `newSignerSeed()` で別々に生成し、秘密鍵として保護し、使用後に一時配列を消去します。署名検証の失敗は `false`、鍵導出・署名・暗号化に使う鍵の不正や復号の失敗は `GeneralSecurityException` で判定できます。

下方示例展示了解密前如何核验签名。API 均为同步调用。分别用 `newRecipientSeed()` 和 `newSignerSeed()` 生成接收种子和签名种子，按私钥保护，并在使用后清除临时数组。验签失败返回 `false`。派生公钥、签名或加密时遇到无效密钥，或解密失败时，抛出 `GeneralSecurityException`。

[Java sample · Javaサンプル · Java 示例](../android/sample/src/main/java/org/pqckit/sample/Profile1Example.java)

## Keystore-backed device login · Keystoreを使うデバイス認証 · 使用 Keystore 的设备认证

```java
import org.pqckit.DeviceSignerStore;
import org.pqckit.PqcKit;
import java.util.Arrays;

// Enrollment
DeviceSignerStore store = new DeviceSignerStore(context);
byte[] seed = PqcKit.newSignerSeed();
byte[] publicKey;
try {
    publicKey = store.save(seed);
} finally {
    Arrays.fill(seed, (byte) 0);
}

// A later login, including after process restart
byte[] responseJson = new DeviceSignerStore(context).respond(
        publicKey, challengeJson, configuredAccount, configuredAudience);
```

Register the returned public key with the service and keep it in the device’s trusted enrollment settings. On a worker thread, pass that key, the original challenge bytes and the configured account and audience to `respond`. Submit the response in the issuing login session. Repeating `save` with the same seed authenticates the existing record.

返された公開鍵をサービスに登録し、端末の信頼済み登録情報にも保存します。認証時はワーカースレッドで、その公開鍵とチャレンジの元のバイト列、設定済みのアカウント・対象サービスを `respond` に渡し、応答を発行元のログインセッションで提出します。同じシードを再び `save` に渡すと、既存の保存内容を検証します。

将返回的公钥注册到服务端，并保存在设备的可信注册配置中。登录时，在工作线程中把该公钥、原始挑战字节以及配置的账户和受众传给 `respond`，然后在签发挑战的会话中提交应答。使用同一种子再次调用 `save` 会验证现有记录。

Each signer has its own Android Keystore AES-256-GCM key. The app's no-backup directory holds a 12-byte IV, the encrypted 64-byte seed and a 16-byte tag. The versioned alias includes the full SHA-256 digest of the public key and is authenticated as associated data. The seed is decrypted in memory for one response and its temporary array is cleared. Handle `GeneralSecurityException` or `IOException` as a failed login. If the wrapping key is lost, follow the service’s device re-enrollment procedure.

署名鍵ごとにAndroid KeystoreのAES-256-GCM鍵を生成します。アプリのバックアップ対象外ディレクトリに保存するのは、12バイトのIV、暗号化した64バイトのシード、16バイトの認証タグです。公開鍵のSHA-256全体を含むバージョン付きエイリアスも追加認証データとして検証します。シードは応答の生成時にメモリ内で復元し、処理後に一時配列を消去します。`GeneralSecurityException` または `IOException` が発生した場合はログイン失敗として扱い、保護鍵を失った場合はサービスの端末再登録手順を使ってください。

每个签名密钥都有独立的 Android Keystore AES-256-GCM 密钥。应用在不参与备份的目录中保存 12 字节 IV、加密后的 64 字节种子和 16 字节认证标签。带版本的别名包含公钥的完整 SHA-256 摘要，并作为附加认证数据参与校验。种子仅在生成应答时解密到内存，随后清空临时数组。遇到 `GeneralSecurityException` 或 `IOException` 时应视为登录失败。若保护密钥丢失，请按服务端的设备重新注册流程处理。

[Android Keystore key parameters · Android Keystoreの鍵設定 · Android Keystore 密钥参数](https://developer.android.com/reference/android/security/keystore/KeyGenParameterSpec.Builder)

### Removing an enrolled signer · 登録した署名鍵の削除 · 删除已登记的签名密钥

```java
store.remove(enrolledPublicKey);
```

Pass the public key returned by `save`. The store deletes that signer’s wrapping key first, then its temporary and published ciphertext files. Keep the public key until the call succeeds so the app can retry after an exception or restart. Repeated removal is safe. For device unenrollment, also revoke the public key on the service so it can reject outstanding challenges and responses already signed by the device.

`save` が返した公開鍵を渡します。対象の保護鍵を先に消去し、続いて暗号化された一時ファイルと保存済みファイルを削除します。例外やアプリの再起動後に同じ呼び出しで再試行できるよう、成功するまでは公開鍵を保持してください。削除済みの鍵をもう一度指定しても成功します。端末の登録解除ではサービス側の公開鍵も失効させ、発行済みチャレンジや端末がすでに署名した応答を拒否できるようにしてください。

传入 `save` 返回的公钥。存储接口先删除该签名密钥的保护密钥，再删除临时和已保存的密文文件。调用成功前请保留公钥，以便在出现异常或应用重启后重试。重复删除也会成功。注销设备时还应在服务端撤销该公钥，以拒绝未完成的挑战及设备已签署的应答。

## Device login · デバイス認証 · 设备认证

```java
byte[] responseJson = PqcKit.respond(enrolledSignerSeed, challengeJson,
                                     configuredAccount, configuredAudience);
```

Pass the original UTF-8 challenge body and the dedicated signing seed registered for this device. Read the expected account and audience from trusted app settings. A malformed challenge or a mismatch in the account, audience or full signing key ID throws `GeneralSecurityException`. Submit the returned JSON bytes in the login session that obtained the challenge. The Rust verifier enforces expiry and consumes each accepted challenge once.

チャレンジのUTF-8本文と、この端末の認証用に登録した署名シードを渡します。期待するアカウントと対象サービスは、アプリの信頼済み設定から取得します。チャレンジの形式が不正な場合や、アカウント・対象サービス・署名鍵ID全体のいずれかが一致しない場合は `GeneralSecurityException` が発生します。戻り値のJSONを、チャレンジを取得したログインセッションで提出してください。期限を確認し、受理したチャレンジを1回だけ消費するのはRustの検証器です。

传入挑战的原始 UTF-8 正文和为本设备认证登记的专用签名种子。从应用的可信配置中读取预期账户与受众。若挑战格式错误，或账户、受众、完整签名密钥标识任一不匹配，方法会抛出 `GeneralSecurityException`。在获取挑战的登录会话中提交返回的 JSON 字节。Rust 验证器检查有效期，每个通过验证的挑战只消费一次。

## Emulator test · エミュレータ検証 · 模拟器验证

Build the sample and test APKs. Pass the serial of a booted arm64 Android emulator. The runner installs both APKs, checks the shared fixtures and asks Rust to decrypt and verify a fresh Android reply. It also checks that Rust accepts a freshly signed Android login response once in the issuing session and rejects submission in another session and replay. Between enrollment and login the runner force-stops the app. It also checks rejection of an altered tag and a deleted wrapping key. Test seeds are packaged only in the test APK.

サンプルとテストAPKをビルドし、起動済みのarm64 Androidエミュレータのシリアルを渡します。両APKをインストールして共通ベクターを検査し、Androidが新規生成した暗号文と署名をRustで復号・検証します。デバイス認証では、Androidが署名した応答をRustが発行元のセッションで1回だけ受理し、別セッションへの提出と再送を拒否することも検査します。登録とログインの間でアプリを強制停止し、再起動後の復元、認証タグの改変時と保護鍵の削除時の拒否も確認します。固定シードはテストAPKだけに含まれます。

构建示例和测试 APK，传入已启动的 arm64 Android 模拟器序列号。脚本安装两个 APK，检查共享测试向量，再由 Rust 解密并验证 Android 新生成的密文和签名。脚本还验证 Rust 仅在签发挑战的会话中接受一次 Android 登录应答，并拒绝跨会话提交和重放。脚本在注册与登录之间强制停止应用，验证重启后可以恢复种子，并在认证标签遭篡改或保护密钥已删除时拒绝恢复。固定测试种子仅随测试 APK 打包。

```sh
./android/gradlew -p android :sample:assembleDebug :sample:assembleDebugAndroidTest
python3 android/test-emulator.py emulator-5554
```
