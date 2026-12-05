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

The Android workflow runs for pull requests and pushes to `main` that change the Android package, Rust core, workspace dependencies or shared fixtures. It builds the release AAR, then checks that the Java sample APK contains the same arm64 JNI library and that the instrumentation APK contains the seven fixtures in their original form. It also inspects the minified APK for a release-mode R8 DEX and the same JNI library. A successful run provides the AAR as `pqc-android-arm64-v8a-<attempt>`, with the attempt number distinguishing reruns.

Androidパッケージ、Rustコア、ワークスペースの依存定義、共通テストデータを変更するPRと `main` へのpushでCIが動きます。リリースAARを生成し、JavaサンプルAPK内のarm64 JNIライブラリがAAR内のものと一致すること、テストAPK内の固定データ7件が原本と一致することを確認します。縮小版APKでも、DEXがR8のリリースモードで生成され、同じJNIライブラリが入っていることを検査します。成功した実行から、実行回数を末尾に付けた `pqc-android-arm64-v8a-<attempt>` という名前でAARを取得できます。

修改 Android 包、Rust 核心、工作区依赖定义或共享测试数据的拉取请求和推送到 `main` 的提交会触发 CI。工作流构建发行版 AAR，核对 Java 示例 APK 中的 arm64 JNI 库与 AAR 一致，并逐字节比对测试 APK 中的七个固定测试文件。此外，还会检查精简版 APK 中的 DEX 由 R8 以发布模式生成，且 JNI 库与 AAR 一致。成功后可下载名为 `pqc-android-arm64-v8a-<attempt>` 的 AAR 构建产物，末尾的运行次数可区分重跑结果。

```sh
./android/gradlew -p android --no-daemon :library:assembleRelease :sample:assembleDebug :sample:assembleDebugAndroidTest :sample:assembleMinified
python3 android/verify-packages.py
python3 android/verify-packages.py --minified
```

[GitHub Actions workflow · ワークフロー定義 · 工作流定义](../.github/workflows/android.yml) · [Release candidate checksums · リリース候補のSHA-256照合 · 候选版本摘要校验](NODE-DISTRIBUTION.md#release-candidates--リリース候補の照合--候选版本校验)

## 16 KiB page alignment · 16 KiBページ境界 · 16 KiB 页对齐

The package checks above inspect every `PT_LOAD` segment in the AAR’s arm64 JNI library. Each segment must declare a power-of-two alignment of at least 16 KiB, with matching file and virtual-address offsets modulo that alignment. The debug and R8 APKs must contain the same library, uncompressed, with its data starting on a 16 KiB boundary. To cross-check the APK layout with Android SDK Build Tools, run the commands below.

上の検査では、AAR内のarm64 JNIライブラリの全ロードセグメント（`PT_LOAD`）について、指定アラインメントが16 KiB以上の2のべき乗であり、ファイルオフセットと仮想アドレスの剰余が一致することを確認します。debug版とR8版のAPKでは、同じライブラリが無圧縮で格納され、データの先頭が16 KiB境界にあることも確認します。APK内の配置は、次のAndroid SDK Build Toolsのコマンドでも照合できます。

上述检查会验证 AAR 中 arm64 JNI 库的每个 `PT_LOAD` 段。各段声明的对齐值须为不小于 16 KiB 的二次幂，文件偏移与虚拟地址对该值取模的结果须相同。调试版和 R8 版 APK 必须以未压缩形式包含同一份库，且库数据从 16 KiB 边界开始。可使用以下 Android SDK Build Tools 命令复核 APK 布局。

```sh
zipalign="$ANDROID_HOME/build-tools/35.0.0/zipalign"
"$zipalign" -c -P 16 4 android/sample/build/outputs/apk/debug/sample-debug.apk
"$zipalign" -c -P 16 4 android/sample/build/outputs/apk/minified/sample-minified.apk
```

[Android page-size guide · Androidのページサイズ対応 · Android 页面大小支持](https://developer.android.com/guide/practices/page-sizes)

### 16 KiB emulator · 16 KiBエミュレータ · 16 KiB 模拟器

Create an arm64 virtual device with the Google APIs 16 KiB system image (`system-images;android-36.1;google_apis_ps16k;arm64-v8a`). After it finishes booting, use its serial from `adb devices` in both commands below. Each run reads the kernel page size with `getconf PAGE_SIZE` and requires 16384 before checking the APK and installing it.

Google APIsの16 KiB用システムイメージ（`system-images;android-36.1;google_apis_ps16k;arm64-v8a`）でarm64の仮想端末を作成します。起動が完了したら、以下の両コマンドに `adb devices` で確認した端末のシリアルを指定します。それぞれの実行で `getconf PAGE_SIZE` の値が16384であることを確認してから、APKの内容を検査し、端末にインストールします。

使用 Google APIs 的 16 KiB 系统镜像（`system-images;android-36.1;google_apis_ps16k;arm64-v8a`）创建 arm64 虚拟设备。设备启动完成后，将以下两条测试命令中的序列号替换为 `adb devices` 显示的值。每次运行先通过 `getconf PAGE_SIZE` 确认内核页大小为 16384 字节，再检查并安装 APK。

```sh
./android/gradlew -p android :sample:assembleDebug :sample:assembleDebugAndroidTest :sample:assembleMinified
python3 android/test-emulator.py --require-16k emulator-5554
python3 android/test-emulator.py --require-16k --minified emulator-5554
```

### App Bundle split installation · App Bundleの分割インストール · App Bundle 分包安装

Use JDK 21 and bundletool 1.18.1. Set `BUNDLETOOL_JAR` to the downloaded JAR and use the serial of a booted 16 KiB arm64 emulator. The commands build the minified App Bundle, read the device configuration and extract the matching APKs. Bundletool uses the local debug keystore for this sample. The runner verifies the R8 base APK and the JNI library in the arm64 split, installs the set together, and compares each installed APK’s SHA-256 with the local files before running Rust device login.

JDK 21とbundletool 1.18.1を使い、`BUNDLETOOL_JAR` に取得したJARのパスを設定します。起動済みの16 KiB arm64エミュレータのシリアルを指定すると、次の手順で縮小版App Bundleからその端末用のAPKを取り出せます。サンプルの分割APKはローカルのデバッグ鍵で署名します。ランナーはbase APKのR8とarm64分割内のJNIを検査して一括インストールし、各APKのSHA-256が端末上でも一致してからRustのデバイス認証を実行します。

使用 JDK 21 和 bundletool 1.18.1，将 `BUNDLETOOL_JAR` 设为已下载的 JAR 路径，并指定已启动的 16 KiB arm64 模拟器序列号。以下命令构建 R8 版 App Bundle，读取设备配置并提取匹配的 APK。示例使用本地调试密钥签名。测试程序检查基础 APK 中的 R8 代码和 arm64 拆分包中的 JNI 库，将各包一同安装，再逐一核对设备上 APK 的 SHA-256，最后运行 Rust 设备认证。

```sh
./android/gradlew -p android :sample:bundleMinified
serial=emulator-5554
split_dir=$(mktemp -d)
java -jar "$BUNDLETOOL_JAR" get-device-spec --adb="$ANDROID_HOME/platform-tools/adb" \
  --device-id="$serial" --output="$split_dir/device.json"
java -jar "$BUNDLETOOL_JAR" build-apks --bundle=android/sample/build/outputs/bundle/minified/sample-minified.aab \
  --device-spec="$split_dir/device.json" --output="$split_dir/sample.apks"
java -jar "$BUNDLETOOL_JAR" extract-apks --apks="$split_dir/sample.apks" \
  --device-spec="$split_dir/device.json" --output-dir="$split_dir/apks"
python3 android/test-emulator.py --splits "$split_dir/apks" "$serial"
```

[Google bundletool 1.18.1](https://github.com/google/bundletool/releases/tag/1.18.1) · [Android bundletool guide · Android公式ガイド · Android 官方指南](https://developer.android.com/tools/bundletool)

### In-place upgrade · 上書き更新 · 原地升级

Use the versionCode 1 APKs in `$split_dir/apks` and the device specification from the preceding commands. On the same emulator, build version 2 using the same local debug keystore. For a repeat run, use a fresh test emulator or two increasing version codes starting at the installed version.

上の手順で生成したversionCode 1のAPK（`$split_dir/apks`）と端末構成を使います。同じデバッグ署名鍵でversionCode 2をビルドし、同じエミュレータで実行します。再実行時は、新しいテスト端末を使うか、現在インストールされているversionCodeを起点に2組のAPKを用意してください。

使用上一步生成的 versionCode 1 拆分包（`$split_dir/apks`）和设备配置。使用同一调试签名密钥构建 versionCode 2，并在同一模拟器上运行。重复测试时，可使用新的测试模拟器，或从已安装版本开始构建两个版本号递增的包。

```sh
./android/gradlew -p android -PpqcSampleVersionCode=2 :sample:bundleMinified
java -jar "$BUNDLETOOL_JAR" build-apks --bundle=android/sample/build/outputs/bundle/minified/sample-minified.aab \
  --device-spec="$split_dir/device.json" --output="$split_dir/v2.apks"
java -jar "$BUNDLETOOL_JAR" extract-apks --apks="$split_dir/v2.apks" \
  --device-spec="$split_dir/device.json" --output-dir="$split_dir/v2"
python3 android/test-emulator.py --splits "$split_dir/apks" --upgrade-to "$split_dir/v2" "$serial"
```

The runner checks the app signing certificate, both installed version codes and every installed APK’s SHA-256. Version 1 creates a random device signer and protects its seed with Android Keystore. Rust registers the public key once. After the in-place update, version 2 receives only that public key and a fresh challenge. On the 16 KiB emulator, the same Rust verifier accepted both responses once and rejected each replay.

ランナーはアプリ署名証明書、端末上の両バージョン番号、各分割APKのSHA-256を照合します。バージョン1が端末内で署名鍵を生成し、Android Keystoreでシードを保護します。Rustが公開鍵を登録するのはこの1回だけです。上書き更新後のバージョン2には、その公開鍵と新しいチャレンジだけを渡します。16 KiBエミュレータで、同じRust検証器が更新前後の応答をそれぞれ1回だけ受理し、再送を拒否しました。

测试程序核对应用签名证书、设备上安装的两个版本号以及每个拆分 APK 的 SHA-256。版本 1 在设备上随机生成签名密钥，并用 Android Keystore 保护种子。Rust 仅登记一次公钥。原地升级后，版本 2 仅收到原公钥和新的挑战。在 16 KiB 模拟器上，同一个 Rust 验证器对升级前后的应答各接受一次，随后均拒绝重放。

### Update signed by an unrelated key · 別の署名鍵による更新 · 使用另一把密钥更新

Use the version 1 splits and device specification from the split-install example. Run this check before the successful version 2 upgrade, or use a fresh equivalent emulator. Build version 2 and sign its entire split set with a temporary, unrelated app key.

分割インストールの例で作成したバージョン1のAPKと端末構成を使います。この検証はバージョン2への正常更新より先に実行するか、同じ構成の新しいエミュレータを使用してください。バージョン2をビルドし、一時的に作成した別のアプリ署名鍵で分割APK一式に署名します。

使用分包安装示例中的版本 1 拆分包和设备配置。在成功升级到版本 2 之前运行此检查，或使用配置相同的新模拟器。构建版本 2，并用一把独立的临时应用签名密钥为整套拆分 APK 签名。

```sh
./android/gradlew -p android -PpqcSampleVersionCode=2 :sample:bundleMinified
keytool -genkeypair -storetype PKCS12 -keystore "$split_dir/unrelated.p12" \
  -storepass android -keypass android -alias unrelated -keyalg RSA -keysize 2048 \
  -validity 7 -dname CN=PQC-Upgrade-Test
java -jar "$BUNDLETOOL_JAR" build-apks --bundle=android/sample/build/outputs/bundle/minified/sample-minified.aab \
  --device-spec="$split_dir/device.json" --output="$split_dir/unrelated.apks" \
  --ks="$split_dir/unrelated.p12" --ks-key-alias=unrelated --ks-pass=pass:android --key-pass=pass:android
java -jar "$BUNDLETOOL_JAR" extract-apks --apks="$split_dir/unrelated.apks" \
  --device-spec="$split_dir/device.json" --output-dir="$split_dir/unrelated"
python3 android/test-emulator.py --splits "$split_dir/apks" --reject-upgrade-to "$split_dir/unrelated" "$serial"
```

On the 16 KiB emulator, Package Manager returned `INSTALL_FAILED_UPDATE_INCOMPATIBLE` for the signing mismatch. The installed versionCode remained 1 and both installed APK hashes matched the originals. After a force-stop, the original app answered a fresh challenge using its Keystore-protected seed. Rust verified it against the public key enrolled before the attempt and rejected a replay.

16 KiBエミュレータではPackage Managerが署名不一致で `INSTALL_FAILED_UPDATE_INCOMPATIBLE` を返しました。端末上のversionCodeは1のままで、両APKのハッシュも元の版と一致しました。強制停止後、元のアプリはKeystoreで保護したシードを復元し、新しいチャレンジに応答しました。Rustは更新前に登録した公開鍵で応答を検証し、再送を拒否しました。

在 16 KiB 模拟器上，包管理器因签名不匹配返回 `INSTALL_FAILED_UPDATE_INCOMPATIBLE`。已安装的 versionCode 仍为 1，两个 APK 的哈希均与原版一致。强制停止后，原应用使用受 Keystore 保护的种子回答了新的挑战。Rust 用更新前登记的公钥验证应答，并拒绝重放。

### Update with proof of signing-key rotation · 署名鍵のローテーション証明付き更新 · 附带签名密钥轮换证明的更新

Use a fresh 16 KiB arm64 emulator. Set `serial` to its adb serial and `BUNDLETOOL_JAR` as above. The following commands use two disposable app signing keys. Version 1 uses the old key. Each version 2 split includes the old key’s authorization for the new key.

新しい16 KiB arm64エミュレータを使い、`serial` にその端末のシリアル、`BUNDLETOOL_JAR` に前述のJARを指定します。以下では検証専用のアプリ署名鍵を2本作成します。バージョン1は旧鍵で署名し、バージョン2の各分割APKには旧鍵が新鍵への移行を承認した証明を含めます。

使用新的 16 KiB arm64 模拟器，将 `serial` 设为其 adb 序列号，并按上文设置 `BUNDLETOOL_JAR`。以下命令创建两把临时应用签名密钥。版本 1 使用旧密钥签名，版本 2 的每个拆分 APK 都包含旧密钥授权轮换至新密钥的证明。

```sh
work=$(mktemp -d)
bundletool() { java -jar "$BUNDLETOOL_JAR" "$@"; }
bundletool get-device-spec --adb="$ANDROID_HOME/platform-tools/adb" --device-id="$serial" --output="$work/device.json"
for key in old new; do
  keytool -genkeypair -storetype PKCS12 -keystore "$work/$key.p12" -storepass android \
    -alias "$key" -keyalg RSA -keysize 2048 -validity 30 -dname "CN=PQC-rotation-$key"
done
"$ANDROID_HOME/build-tools/35.0.0/apksigner" rotate --out "$work/lineage" \
  --old-signer --ks "$work/old.p12" --ks-pass pass:android --set-installed-data true --set-rollback false \
  --new-signer --ks "$work/new.p12" --ks-pass pass:android
printf 'ks=%s\nks-key-alias=old\nks-pass=pass:android\n' "$work/old.p12" > "$work/old.properties"

make_splits() {
  version=$1
  key=$2
  shift 2
  ./android/gradlew -p android "-PpqcSampleVersionCode=$version" :sample:bundleMinified &&
    bundletool build-apks --bundle=android/sample/build/outputs/bundle/minified/sample-minified.aab \
      --device-spec="$work/device.json" --output="$work/v$version.apks" \
      --ks="$work/$key.p12" --ks-key-alias="$key" --ks-pass=pass:android "$@" &&
    bundletool extract-apks --apks="$work/v$version.apks" --device-spec="$work/device.json" --output-dir="$work/v$version"
}
make_splits 1 old
make_splits 2 new --oldest-signer="$work/old.properties" --lineage="$work/lineage"
python3 android/test-emulator.py --splits "$work/v1" --rotate-upgrade-to "$work/v2" "$serial"
```

On the API 36.1 emulator, the update succeeded. Both installed APK hashes matched version 2. Android reported the new certificate as current and the old certificate as its immediate predecessor. A single Rust enrollment verified fresh responses before and after rotation and rejected each replay. The same version 2 bundle signed by the same new key without the proof was rejected.

API 36.1エミュレータで更新に成功し、端末上の両APKのハッシュがバージョン2と一致しました。Androidの署名履歴でも現在の証明書が新鍵、その直前が旧鍵でした。Rustは初回登録した端末公開鍵で更新前後の異なる応答を検証し、各応答の再送を拒否しました。同じバージョン2を同じ新鍵で署名し、証明を含めなかった場合は更新が拒否されました。

在 API 36.1 模拟器上更新成功，设备上的两个 APK 哈希均与版本 2 一致。Android 报告新证书为当前签名证书，旧证书为其直接前任。Rust 使用初次登记的设备公钥验证了轮换前后两个不同挑战的应答，并拒绝了各自的重放。同一版本 2 使用同一把新密钥签名但不附带证明时，更新被拒绝。

### Update signed by the retired key · ローテーション後の旧鍵による更新 · 轮换后使用旧密钥更新

Use the keys, split sets and `make_splits` function from the rotation example. On a fresh emulator, replace its final test command with these two commands. Version 3 uses the original app key alone. The version 2 lineage grants the old signer no rollback capability.

上の手順で作成した鍵、分割APK、`make_splits` 関数を使います。新しいエミュレータで、上の手順の最後のテストコマンドを次の2行に置き換えてください。バージョン3は初版と同じ旧鍵だけで署名し、バージョン2のローテーション証明では旧鍵のロールバック権限を無効にします。

使用上例的密钥、拆分 APK 和 `make_splits` 函数。在新的模拟器上，用以下两条命令替换上例最后的测试命令。版本 3 仅用初版的旧密钥签名，版本 2 的轮换证明未授予旧签名者回滚权限。

```sh
make_splits 3 old
python3 android/test-emulator.py --splits "$work/v1" --rotate-upgrade-to "$work/v2" \
  --reject-retired-signer "$work/v3" "$serial"
```

On the API 36.1 emulator with 16384-byte pages, the update from version 1 to 2 succeeded. Package Manager rejected version 3 with `INSTALL_FAILED_UPDATE_INCOMPATIBLE` for a signature mismatch. Both installed split hashes still matched version 2, and the new certificate remained current. After a force-stop, the app answered a third fresh challenge. Rust verified all three responses against the single version 1 enrollment and rejected each replay.

ページサイズが16384バイトのAPI 36.1エミュレータで、バージョン1から2への更新は成功し、バージョン3への更新は署名不一致（`INSTALL_FAILED_UPDATE_INCOMPATIBLE`）で拒否されました。端末上の両APKのハッシュはバージョン2と一致し、現在の署名者も新鍵のままでした。強制停止後の3回目の認証を含め、Rustは初版で登録した1本の端末公開鍵で異なる3件の応答を検証し、それぞれの再送を拒否しました。

在页大小为 16384 字节的 API 36.1 模拟器上，版本 1 成功升级到版本 2。包管理器因签名不匹配（`INSTALL_FAILED_UPDATE_INCOMPATIBLE`）拒绝了版本 3。设备上的两个 APK 哈希仍与版本 2 一致，当前签名者仍是新证书。强制停止后，应用成功应答第三个新挑战。Rust 仅用版本 1 登记的设备公钥验证了三次应答，并拒绝了各自的重放。

### Retry version 3 with the current signer · 新鍵で第3版の更新を再試行 · 使用当前密钥重试版本 3

On a fresh emulator, follow the preceding example through `make_splits 3 old`. Before running its test command or rebuilding the app, use the following commands to sign the same version 3 App Bundle with the new key and run all four authentication checks against the original enrollment.

新しいエミュレータで、前の例の `make_splits 3 old` までを実行します。その直後に、同じ第3版のApp Bundleを新鍵で署名します。前の例のテストコマンドを以下に置き換えると、初版で登録した端末鍵を使い、一連の更新を通じて4回の認証を検証できます。

在新的模拟器上，执行上例直到 `make_splits 3 old`。在重新构建应用或运行上例的测试命令之前，执行以下命令，用新密钥为同一个版本 3 App Bundle 签名，并凭初版登记的设备密钥连续验证四次认证。

```sh
bundletool build-apks --bundle=android/sample/build/outputs/bundle/minified/sample-minified.aab \
  --device-spec="$work/device.json" --output="$work/v3-new.apks" \
  --ks="$work/new.p12" --ks-key-alias=new --ks-pass=pass:android
bundletool extract-apks --apks="$work/v3-new.apks" --device-spec="$work/device.json" --output-dir="$work/v3-new"
python3 android/test-emulator.py --splits "$work/v1" --rotate-upgrade-to "$work/v2" \
  --reject-retired-signer "$work/v3" --retry-current-signer "$work/v3-new" "$serial"
```

On the API 36.1 arm64 emulator with 16384-byte pages, both version 3 split sets had identical application contents. Android rejected the old signature with `INSTALL_FAILED_UPDATE_INCOMPATIBLE` and kept version 2. It then accepted version 3 signed with the new key alone. Both installed APK hashes matched the retry. One Rust enrollment verified four distinct challenges, including the final version 3 login, and rejected every replay.

ページサイズが16384バイトのAPI 36.1 arm64エミュレータで、署名違いの第3版の両分割APKに同じアプリ内容が入っていることを確認しました。Androidは旧鍵署名版を `INSTALL_FAILED_UPDATE_INCOMPATIBLE` で拒否して第2版を維持し、続いて新鍵だけで署名した第3版への更新を受理しました。端末上の両APKのハッシュは新鍵署名版と一致しました。Rustは初版で登録した端末公開鍵で第3版までの異なる4件のチャレンジ応答を検証し、各応答の再送を拒否しました。

在页大小为 16384 字节的 API 36.1 arm64 模拟器上，两套版本 3 拆分包的应用内容一致。Android 以 `INSTALL_FAILED_UPDATE_INCOMPATIBLE` 拒绝旧密钥签名的包并保留版本 2，随后成功安装仅由新密钥签名的版本 3。已安装的两个 APK 哈希均与重试包一致。Rust 仅用初版登记的设备公钥验证了四个不同挑战的应答，包括版本 3 的最终登录，并拒绝了每次重放。

### Retired-key version 4 · 旧鍵署名の第4版 · 旧密钥签名的版本 4

On a fresh emulator, prepare both version 3 split sets as above. Replace the previous test command with the two commands below. The runner checks that both version 4 splits have a higher versionCode and the original app signing certificate before attempting installation.

新しいエミュレータで、上の手順に従って署名違いの第3版を2組用意し、最後のテストコマンドを以下の2行に置き換えます。ランナーは第4版の両分割APKで、versionCodeが第3版より大きく、署名証明書が初版のものと一致することを確認してから更新を試みます。

在新的模拟器上按上例准备两套版本 3 拆分包，并用以下两条命令替换最后的测试命令。运行程序在安装前检查版本 4 的两个 APK，确认版本号高于版本 3，且签名证书与初版一致。

```sh
make_splits 4 old
python3 android/test-emulator.py --splits "$work/v1" --rotate-upgrade-to "$work/v2" \
  --reject-retired-signer "$work/v3" --retry-current-signer "$work/v3-new" --reject-after-retry "$work/v4" "$serial"
```

On the API 36.1 arm64 emulator with 16384-byte pages and rollback disabled for the old signer, Android rejected version 4 with `INSTALL_FAILED_UPDATE_INCOMPATIBLE`. The installed versionCode and both APK hashes still matched version 3 signed by the new key alone. After a force-stop, Rust accepted a fifth fresh challenge response against the version 1 enrollment and rejected its replay.

旧署名鍵のロールバック権限を無効にしたAPI 36.1の16 KiB arm64エミュレータで、Androidは署名不一致（`INSTALL_FAILED_UPDATE_INCOMPATIBLE`）で第4版を拒否しました。端末上のversionCodeと両APKのハッシュは新鍵だけで署名した第3版と一致しました。強制停止後も、Rustは初版で登録した公開鍵で5回目の新しいチャレンジ応答を検証し、その再送を拒否しました。

在页大小为 16384 字节的 API 36.1 arm64 模拟器上，旧签名密钥未获回滚权限。Android 因签名不匹配（`INSTALL_FAILED_UPDATE_INCOMPATIBLE`）拒绝了版本 4。设备上的版本号和两个 APK 的哈希仍与仅由新密钥签名的版本 3 一致。强制停止后，Rust 使用初版登记的公钥验证了第五个新挑战的应答，并拒绝其重放。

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

### R8 consumer · R8で縮小した利用アプリ · R8 精简版示例

The `minified` sample uses release optimization, a local debug signing key for installation and the keep rules packaged in the AAR. Its instrumentation runs inside the optimized APK. The test encrypts, signs, verifies and decrypts a binary document, then uses a Keystore-backed signer to answer the Rust verifier’s fixed and fresh challenges. The runner supplies the public test seed at runtime.

`minified` サンプルはリリース用の最適化とAAR同梱の保持ルールを使い、エミュレータへの導入用にデバッグ鍵でAPKに署名します。テストは縮小済みAPKの中でバイナリ文書を暗号化・署名・検証・復号します。さらに、実行時に渡した公開のテストシードをKeystoreで保護し、Rust検証器の固定チャレンジと新規チャレンジに応答します。

`minified` 示例使用发布模式优化和 AAR 自带的保留规则，以本地调试密钥签名供模拟器安装。测试在优化后的 APK 内加密二进制文档、签名、验签并解密，再用 Keystore 保护的签名种子应答 Rust 验证器的固定挑战及新挑战。公开的测试种子由测试程序在运行时传入。

```sh
./android/gradlew -p android :sample:assembleMinified
python3 android/test-emulator.py --minified emulator-5554
```
